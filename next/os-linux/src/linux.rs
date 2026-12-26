//! The [`Os`] of Linux.

use std::io::{Read as _, Write as _};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use keyrx_engine::{Key, Micros};
use keyrx_host::last_look::LastLook;
use keyrx_host::os::{Event, Keyboard, KeyboardId, Os, OsError, Signal, Taken, Waker};
use keyrx_host::protocol::Reason;
use nix::errno::Errno;
use nix::poll::{ppoll, PollFd, PollFlags};
use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify};
use nix::sys::time::TimeSpec;

use crate::claim::Claims;
use crate::clock;
use crate::find::{find, Found};
use crate::input::{signal, Grab, Input, Read};
use crate::keys::key_of;
use crate::last_look;
use crate::output::Output;
use crate::sync::Raw;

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
    /// Names of keyboards that no other keyrx may use, plugged in or not.
    claims: Claims,
    /// Every keyboard seen, by its place in sysfs.
    known: Vec<Known>,
    next_id: u32,
    /// Keyboards that are taken or watched until their keys are up.
    inputs: Vec<Input>,
    /// Those that are taken, for a last look if this one hangs.
    taken: last_look::Taken,
}

struct Known {
    id: KeyboardId,
    device: PathBuf,
    node: PathBuf,
    name: String,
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
        let claims = Claims::open().map_err(|e| OsError(format!("/dev/uinput: {e}")))?;
        std::thread::sleep(SETTLE);
        Ok(Self {
            output,
            changes,
            waker: Arc::new(waker),
            woken,
            claims,
            known: Vec::new(),
            next_id: 0,
            inputs: Vec::new(),
            taken: last_look::Taken::default(),
        })
    }

    /// Types keys that were pressed while nobody but we saw the keyboard, as
    /// plain as the keyboard is.
    fn type_plain(&mut self, codes: &[u16]) -> Result<(), OsError> {
        let tap = |&code: &u16| [1, 0].map(|value| Raw::Key { code, value });
        let taps = codes.iter().flat_map(tap).filter_map(signal);
        self.send(&taps.collect::<Vec<_>>())
    }

    fn id_of(&mut self, found: &Found) -> KeyboardId {
        let mut known = self.known.iter();
        if let Some(known) = known.find(|k| k.device == found.device) {
            return known.id;
        }
        let id = KeyboardId(self.next_id);
        self.next_id += 1;
        self.known.push(Known {
            id,
            device: found.device.clone(),
            node: found.node.clone(),
            name: found.names.first().cloned().unwrap_or_default(),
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
        self.taken
            .forget_unless(|id| known.iter().any(|k| k.id == id));
        let keyboards = found.into_iter().map(|f| {
            let id = self.id_of(&f);
            f.keyboard(id)
        });
        Ok(keyboards.collect())
    }

    fn claim(&mut self, id: KeyboardId) -> Result<bool, Reason> {
        let known = self.known.iter().find(|k| k.id == id);
        let known = known.ok_or(Reason::Gone)?;
        let claimed = self.claims.claim(&known.name);
        claimed.map_err(|e| Reason::CannotLock {
            detail: e.to_string(),
        })
    }

    fn take(&mut self, id: KeyboardId) -> Result<Taken, Reason> {
        let node = self.known.iter().find(|k| k.id == id);
        let node = node.map(|k| k.node.clone());
        let node = node.ok_or(Reason::Gone)?;
        let open = self.inputs.iter().position(|i| i.id == id);
        let mut input = match open {
            Some(at) => self.inputs.swap_remove(at),
            None => Input::open(id, &node)?,
        };
        let grab = input.take(&node)?;
        if input.taken {
            self.taken.add(id, input.fd(), input.since());
        }
        self.inputs.push(input);
        match grab {
            Grab::Yes => return Ok(Taken::Yes),
            Grab::KeysDown => {}
            // The others see the releases.
            Grab::Missed(codes) => self.type_plain(&codes)?,
        }
        Ok(Taken::KeysDown)
    }

    fn let_go(&mut self, id: KeyboardId) -> Vec<(Micros, Signal)> {
        let mut last = Vec::new();
        self.taken.forget_unless(|taken| taken != id);
        if let Some(at) = self.inputs.iter().position(|i| i.id == id) {
            let mut input = self.inputs.swap_remove(at);
            let missed = input.let_go(&mut last);
            // If the keys cannot be sent, the next call that sends says it.
            let _ = self.type_plain(&missed);
            // Each of its files takes the kernel milliseconds to close, and the
            // keys that are held have to be released now. If there is no
            // thread, they are closed here.
            let _ = std::thread::Builder::new().spawn(move || drop(input));
        }
        let named = last.into_iter();
        named
            .filter_map(|(at, raw)| Some((at, signal(raw)?)))
            .collect()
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
        self.taken.forget_unless(|id| !gone.contains(&id));
        for keyboard in gone {
            events.push(Event::Unplugged { at: now, keyboard });
        }
        if self.devices_changed() {
            events.push(Event::KeyboardsChanged);
        }
        Ok(read_up_to)
    }

    fn stuck(&self) -> Vec<Key> {
        let codes = self.inputs.iter().flat_map(Input::stuck);
        codes.filter_map(|&code| key_of(code)).collect()
    }

    fn notes(&self) -> Vec<Reason> {
        let keys = self.stuck();
        let names = keys.iter().filter_map(|key| key.name());
        let keys: Vec<_> = names.map(str::to_owned).collect();
        let any = !keys.is_empty();
        any.then_some(Reason::KeysStayDown { keys })
            .into_iter()
            .collect()
    }

    fn last_look(&self) -> Option<Box<dyn LastLook>> {
        Some(Box::new(self.taken.clone()))
    }

    fn send(&mut self, signals: &[Signal]) -> Result<(), OsError> {
        let sent = self.output.send(signals);
        sent.map_err(|e| OsError(format!("keys cannot be sent: {e}")))
    }
}
