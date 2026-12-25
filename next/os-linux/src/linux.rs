//! The [`Os`] of Linux.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read as _, Write as _};
use std::os::fd::AsFd;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use keyrx_engine::Micros;
use keyrx_host::os::{Event, Keyboard, KeyboardId, Os, OsError, Signal, Taken, Waker};
use nix::errno::Errno;
use nix::fcntl::OFlag;
use nix::poll::{ppoll, PollFd, PollFlags};
use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify};
use nix::sys::time::TimeSpec;

use crate::clock;
use crate::find::{find, Found};
use crate::input::{signal, Input, Read};
use crate::output::Output;

const NODES: &str = "/dev/input";

/// The desktop needs a moment to notice a new keyboard; what is typed on it
/// before that is lost. So nothing is taken until then.
const SETTLE: Duration = Duration::from_millis(300);

pub struct Linux {
    output: Output,
    /// Says when a device appears, goes, or gets other rights.
    changes: Inotify,
    waker: Arc<UnixStream>,
    woken: UnixStream,
    /// Every keyboard seen, by its place in sysfs.
    known: Vec<Known>,
    next_id: u32,
    /// Keyboards that are taken or watched until their keys are up.
    inputs: Vec<Input>,
}

struct Known {
    id: KeyboardId,
    device: PathBuf,
    node: PathBuf,
    /// Locked, as long as this process uses the keyboard.
    claim: Option<File>,
}

fn failed(what: &str) -> impl Fn(Errno) -> OsError + '_ {
    move |e| OsError(format!("{what}: {e}"))
}

impl Linux {
    /// Makes the output. Takes nothing.
    ///
    /// # Errors
    ///
    /// When a right is missing.
    pub fn open() -> Result<Self, OsError> {
        let changes = Inotify::init(InitFlags::IN_NONBLOCK | InitFlags::IN_CLOEXEC);
        let changes = changes.map_err(failed("inotify"))?;
        let flags = AddWatchFlags::IN_CREATE | AddWatchFlags::IN_DELETE | AddWatchFlags::IN_ATTRIB;
        changes.add_watch(NODES, flags).map_err(failed(NODES))?;
        let pair = || -> std::io::Result<_> {
            let (waker, woken) = UnixStream::pair()?;
            waker.set_nonblocking(true)?;
            woken.set_nonblocking(true)?;
            Ok((waker, woken))
        };
        let (waker, woken) = pair().map_err(|e| OsError(e.to_string()))?;
        let output = Output::create()?;
        std::thread::sleep(SETTLE);
        Ok(Self {
            output,
            changes,
            waker: Arc::new(waker),
            woken,
            known: Vec::new(),
            next_id: 0,
            inputs: Vec::new(),
        })
    }

    fn id_of(&mut self, found: &Found) -> KeyboardId {
        let mut known = self.known.iter();
        if let Some(known) = known.find(|k| k.device == found.device) {
            return known.id;
        }
        let id = KeyboardId(self.next_id);
        self.next_id += 1;
        let (device, node) = (found.device.clone(), found.node.clone());
        self.known.push(Known {
            id,
            device,
            node,
            claim: None,
        });
        id
    }

    /// Sleeps until a file has something to say.
    fn sleep(&self, until: Option<Micros>) -> Result<(), OsError> {
        let mut files = vec![
            PollFd::new(self.woken.as_fd(), PollFlags::POLLIN),
            PollFd::new(self.changes.as_fd(), PollFlags::POLLIN),
        ];
        let inputs = self.inputs.iter();
        files.extend(inputs.map(|i| PollFd::new(i.fd(), PollFlags::POLLIN)));
        let left = until.map(|until| {
            let left = until.saturating_sub(clock::now());
            TimeSpec::from(Duration::from_micros(left))
        });
        let left = if self.inputs.iter().any(Input::has_work) {
            Some(TimeSpec::from(Duration::ZERO))
        } else {
            left
        };
        match ppoll(&mut files, left, None) {
            Ok(_) | Err(Errno::EINTR) => Ok(()),
            Err(e) => Err(OsError(format!("waiting for keys: {e}"))),
        }
    }

    fn devices_changed(&self) -> bool {
        let mut changed = false;
        while let Ok(events) = self.changes.read_events() {
            // Without a name the kernel had more to say than it could keep.
            changed |= events.iter().any(|e| {
                let name = e.name.as_ref().map(|n| n.to_string_lossy());
                name.is_none_or(|n| n.starts_with("event"))
            });
        }
        changed
    }
}

impl Os for Linux {
    fn now(&self) -> Micros {
        clock::now()
    }

    fn waker(&self) -> Waker {
        let waker = Arc::clone(&self.waker);
        Arc::new(move || {
            // If it is full, the other side wakes up anyway.
            let _ = (&*waker).write(&[0]);
        })
    }

    fn keyboards(&mut self) -> Result<Vec<Keyboard>, OsError> {
        let found = find().map_err(|e| OsError(format!("looking for keyboards: {e}")))?;
        self.known
            .retain(|k| found.iter().any(|f| f.device == k.device));
        // One that waits for its keys and is unplugged would wake us for ever.
        let known = &self.known;
        self.inputs.retain(|i| known.iter().any(|k| k.id == i.id));
        let keyboards = found.into_iter().map(|f| {
            let id = self.id_of(&f);
            f.keyboard(id)
        });
        Ok(keyboards.collect())
    }

    /// The lock is on the device file, so it holds for every keyrx of the
    /// computer, whoever started it, and goes with the process.
    fn claim(&mut self, id: KeyboardId) -> Result<bool, OsError> {
        let known = self.known.iter_mut().find(|k| k.id == id);
        let known = known.ok_or_else(|| OsError("it is gone".into()))?;
        let said = |e: std::io::Error| OsError(format!("{}: {e}", known.node.display()));
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(OFlag::O_NONBLOCK.bits())
            .open(&known.node)
            .map_err(said)?;
        match file.try_lock() {
            Ok(()) => {
                known.claim = Some(file);
                Ok(true)
            }
            Err(TryLockError::WouldBlock) => Ok(false),
            Err(TryLockError::Error(e)) => Err(said(e)),
        }
    }

    fn take(&mut self, id: KeyboardId) -> Result<Taken, OsError> {
        let node = self.known.iter().find(|k| k.id == id);
        let node = node.map(|k| k.node.clone());
        let node = node.ok_or_else(|| OsError("it is gone".into()))?;
        let open = self.inputs.iter().position(|i| i.id == id);
        let mut input = match open {
            Some(at) => self.inputs.swap_remove(at),
            None => Input::open(id, &node)?,
        };
        let taken = input.take(&node)?;
        self.inputs.push(input);
        Ok(taken)
    }

    fn let_go(&mut self, id: KeyboardId) {
        if let Some(at) = self.inputs.iter().position(|i| i.id == id) {
            self.inputs.swap_remove(at).let_go();
        }
    }

    fn wait(&mut self, until: Option<Micros>, events: &mut Vec<Event>) -> Result<Micros, OsError> {
        self.sleep(until)?;
        // Taken before reading, so everything older is read.
        let now = clock::now();
        let mut read_up_to = now;
        let _ = self.woken.read(&mut [0; 64]);
        let before = events.len();
        let mut gone = Vec::new();
        let mut raws = Vec::new();
        for input in &mut self.inputs {
            let keyboard = input.id;
            if !input.taken {
                if input.is_ready() {
                    events.push(Event::Ready(keyboard));
                }
                continue;
            }
            let read = input.read(now, &mut raws);
            match read.map_err(|e| OsError(format!("a keyboard cannot be read: {e}")))? {
                Read::All => {}
                Read::UpTo(at) => read_up_to = read_up_to.min(at),
                Read::Gone => gone.push(keyboard),
            }
            events.extend(raws.drain(..).filter_map(|(at, raw)| {
                Some(Event::Input {
                    at,
                    keyboard,
                    signal: signal(raw)?,
                })
            }));
        }
        let time = |event: &Event| match event {
            Event::Input { at, .. } => *at,
            _ => 0,
        };
        if let Some(new) = events.get_mut(before..) {
            new.sort_by_key(time);
        }
        self.inputs.retain(|i| !gone.contains(&i.id));
        for keyboard in gone {
            events.push(Event::Unplugged { at: now, keyboard });
        }
        if self.devices_changed() {
            events.push(Event::KeyboardsChanged);
        }
        Ok(read_up_to)
    }

    fn send(&mut self, signals: &[Signal]) -> Result<(), OsError> {
        let sent = self.output.send(signals);
        sent.map_err(|e| OsError(format!("keys cannot be sent: {e}")))
    }
}
