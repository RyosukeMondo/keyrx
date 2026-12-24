//! The part that talks to Windows: one thread for the hook, one for Raw Input,
//! one to send stopped keys again. Each keeps its own list and hands it over
//! at the end, so nothing is shared while keys are typed.

mod hook;
mod raw;
mod resend;

use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Console::{
    FlushConsoleInputBuffer, GetStdHandle, STD_INPUT_HANDLE,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    PeekMessageW, PostThreadMessageW, MSG, PM_NOREMOVE, WM_QUIT,
};

use crate::report::Run;
use crate::stroke::{Device, Stroke};
use crate::Micros;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Look only.
    Watch,
    /// Hold every key back until Raw Input names its keyboard, at most so long.
    Wait(Micros),
    /// Stop every key and send it again.
    Swallow,
}

/// Raw Input named the keyboard of a stroke.
type Named = (Micros, Stroke, Device);

const LET_KEYS_GO: Duration = Duration::from_millis(500);
/// If the run does not end by itself, the program does.
const LATE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy)]
struct Clock(Instant);

impl Clock {
    fn now(self) -> Micros {
        u64::try_from(self.0.elapsed().as_micros()).unwrap_or(u64::MAX)
    }
}

/// A thread with a message loop, ended by `WM_QUIT`.
struct Looping<T> {
    id: u32,
    thread: JoinHandle<T>,
}

impl<T> Looping<T> {
    fn end(self) -> Result<T, String> {
        // SAFETY: only posts a message; a thread that is gone gives an error.
        unsafe { PostThreadMessageW(self.id, WM_QUIT, 0, 0) };
        self.thread
            .join()
            .map_err(|_| "a thread of the probe failed".to_owned())
    }
}

/// Starts `body`, which must call the given function once it is ready.
fn looping<T: Send + 'static>(
    body: impl FnOnce(&dyn Fn(Result<(), String>)) -> T + Send + 'static,
) -> Result<Looping<T>, String> {
    let (ready, is_ready) = channel();
    let thread = std::thread::spawn(move || {
        // SAFETY: plain calls about this thread; peeking makes its queue, so
        // that `WM_QUIT` cannot come too early.
        let id = unsafe {
            let mut message: MSG = std::mem::zeroed();
            PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
            GetCurrentThreadId()
        };
        body(&|started: Result<(), String>| {
            let _ = ready.send(started.map(|()| id));
        })
    });
    let id = is_ready
        .recv()
        .map_err(|_| "a thread of the probe did not start".to_owned())??;
    Ok(Looping { id, thread })
}

/// Measures for `seconds`, or until both Ctrl and Esc are pressed.
///
/// # Errors
/// If Windows refuses the hook or Raw Input.
pub fn run(mode: Mode, seconds: u64) -> Result<Run, String> {
    let clock = Clock(Instant::now());
    let length = Duration::from_secs(seconds);
    exit_if_stuck(length + LATE);

    let (named, names): (Sender<Named>, Receiver<Named>) = channel();
    let (again, to_send) = channel();
    let (stop, stopped) = channel();
    let waits = matches!(mode, Mode::Wait(_));
    let raw = looping(move |ready| raw::listen(clock, waits.then_some(named), ready))?;
    let side = hook::Side::new(clock, mode, length, names, again, stop);
    let hook = match looping(move |ready| hook::listen(side, ready)) {
        Ok(hook) => hook,
        Err(why) => {
            raw.end()?;
            return Err(why);
        }
    };
    let sender = std::thread::spawn(move || {
        for stroke in to_send {
            resend::send(stroke);
        }
    });

    // Either the time is over or the emergency keys were pressed.
    let _ = stopped.recv_timeout(length);
    std::thread::sleep(LET_KEYS_GO);
    let (hooks, held) = hook.end()?;
    // The hook is gone, and with it the last thing to send.
    let _ = sender.join();
    for stroke in held {
        resend::send(stroke);
    }
    let (raws, devices) = raw.end()?;
    forget_typed_text();
    Ok(Run {
        hooks,
        raws,
        devices,
        waited: waits,
    })
}

/// Keys typed while the window of the probe was in front would otherwise land
/// in the shell after the end, and could even run as a command.
fn forget_typed_text() {
    // SAFETY: a call about our own input; it fails harmlessly without one.
    unsafe { FlushConsoleInputBuffer(GetStdHandle(STD_INPUT_HANDLE)) };
}

/// Windows takes the hook away when the program ends, however it ends.
fn exit_if_stuck(after: Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(after);
        eprintln!("The run did not end in time; the probe stops itself. No result.");
        std::process::exit(3);
    });
}
