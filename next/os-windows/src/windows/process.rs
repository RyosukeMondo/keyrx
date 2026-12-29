//! The [`Platform`] of Windows, and how the worker opens the keyboard.

use std::io::{Error, Result, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use keyrx_engine::Micros;
use keyrx_host::beat::Beat;
use keyrx_host::os::OsError;
use keyrx_host::platform::{Listener, Platform, Stop, Stream};
use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
use windows_sys::Win32::System::Console::{
    GetStdHandle, SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_C_EVENT, STD_OUTPUT_HANDLE,
};
use windows_sys::Win32::System::Pipes::{SetNamedPipeHandleState, PIPE_NOWAIT};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, SetEvent, TerminateProcess, WaitForMultipleObjects, CREATE_NO_WINDOW,
    INFINITE,
};

use super::memory::Shared;
use super::{drivers, ending, eyes, hook, look, machine, now, pipe};
use crate::front::Front;
use crate::life::{Life, Pulse};
use crate::machine::Machine as _;
use crate::os::Windows;
use crate::output::release;

#[derive(Clone, Copy, Debug)]
pub struct Pc;

/// What this process shares with the other one of the service.
static SHARED: OnceLock<Shared> = OnceLock::new();
/// The thread to ask for a sign of life.
static HOOK_THREAD: OnceLock<u32> = OnceLock::new();
/// Ends this process in order.
static STOP: OnceLock<Stop> = OnceLock::new();

/// Code of a process that ended itself because of a failure.
const FAILED: u32 = 70;
/// How long this process may take to end in order when Windows waits for it.
const TIME_TO_END: Duration = Duration::from_secs(4);

fn shared(make: impl FnOnce() -> Result<Shared>) -> Result<&'static Shared> {
    if let Some(shared) = SHARED.get() {
        return Ok(shared);
    }
    let made = make()?;
    Ok(SHARED.get_or_init(|| made))
}

/// Opens the keyboard for the loop. Takes nothing.
///
/// # Errors
///
/// When this is not a worker, or Windows refuses a thread.
pub fn open() -> std::result::Result<Windows<machine::Real>, OsError> {
    let shared = shared(Shared::take).map_err(|e| OsError(e.to_string()))?;
    let front = Arc::new(Front::default());
    let machine = machine::Real::open(&front, shared.board)?;
    let _ = HOOK_THREAD.set(machine.hook_thread());
    let wake = machine.waker();
    eyes::watch_keys(Arc::clone(&front), Arc::clone(&wake))?;
    // After the window that hears of changes, so that none is missed.
    let seen = drivers::follow(&front, wake)?;
    Ok(Windows::new(machine, front, shared.board, seen))
}

/// The user signs out, switches the computer off, or closes the console window:
/// Windows ends this process as soon as this returns.
fn end_in_order() {
    if let Some(stop) = STOP.get() {
        stop();
        std::thread::sleep(TIME_TO_END);
    }
}

unsafe extern "system" fn on_console(what: u32) -> i32 {
    if matches!(what, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
        if let Some(stop) = STOP.get() {
            stop();
        }
    } else {
        end_in_order();
    }
    1
}

/// The pipe to the watchdog, seen from the worker.
struct Real(&'static Shared);

impl Pulse for Real {
    fn write(&mut self, bytes: [u8; 2]) -> bool {
        super::fault::at("loop");
        // Full means that nobody reads; that is counted by `watchdog`.
        let mut out = std::io::stdout().lock();
        out.write_all(&bytes).and_then(|()| out.flush()).is_ok()
    }

    fn ask_hook_thread(&mut self) {
        if let Some(id) = HOOK_THREAD.get() {
            hook::nudge(*id);
        }
    }

    fn hook_thread(&self) -> Micros {
        HOOK_THREAD.get().map_or_else(now, |_| hook::sign())
    }

    fn give_up(&mut self) {
        eprintln!("keyrx: the keyboard hook hangs");
        // The watchdog releases the keys: from here every one would have to
        // wait for that hook.
        Pc.end_at_once()
    }

    fn late(&self, by: Micros) {
        if std::env::var_os(hook::SAY_TIMES).is_some() {
            eprintln!("keyrx: the loop was late: {} ms", by / 1000);
        }
    }

    fn watchdog(&self) -> u32 {
        self.0.board.watch()
    }
}

impl Platform for Pc {
    fn usual_socket(&self) -> Option<PathBuf> {
        pipe::usual_name().ok()
    }

    fn listen(&self, at: &Path) -> std::result::Result<Box<dyn Listener>, String> {
        let raised = look::is_raised();
        if raised && !is_protected() {
            return Err(
                "it was started as an administrator, but every program of the user could \
                 change it; start it without that, or choose \"Work in windows of an \
                 administrator, too\" in the menu of keyrx-tray"
                    .into(),
            );
        }
        Ok(Box::new(pipe::Door::open(at, raised)?))
    }

    fn connect(&self, at: &Path) -> Result<Arc<dyn Stream>> {
        Ok(Arc::new(pipe::connect(at)?))
    }

    fn when_asked_to_stop(&self, stop: Stop) -> Result<()> {
        if STOP.set(stop).is_err() {
            return Err(Error::other("it is heard already"));
        }
        // SAFETY: a function that stays loaded as long as the process.
        if unsafe { SetConsoleCtrlHandler(Some(on_console), 1) } == 0 {
            return Err(super::why());
        }
        ending::watch(end_in_order)?;
        if let Some(shared) = SHARED.get().filter(|s| s.watchdog.is_some()) {
            std::thread::Builder::new().spawn(move || follow_the_watchdog(shared))?;
        }
        Ok(())
    }

    fn beat(&self, freeze: Duration) -> Result<Box<dyn Beat>> {
        let shared = shared(Shared::take)?;
        // SAFETY: the pipe of this process; the mode is read in the call.
        unsafe {
            let pipe = GetStdHandle(STD_OUTPUT_HANDLE);
            let null = std::ptr::null();
            // A watchdog that does not read must not stop the keys.
            if SetNamedPipeHandleState(pipe, &PIPE_NOWAIT, null, null) == 0 {
                return Err(super::why());
            }
        }
        let freeze = Micros::try_from(freeze.as_micros()).unwrap_or(Micros::MAX);
        Ok(Box::new(Life::new(Real(shared), freeze, now())))
    }

    fn starting(&self, worker: &mut Command) {
        // Without it the worker says why it cannot work.
        if let Ok(shared) = shared(Shared::make) {
            let (name, value) = shared.given();
            shared.board.forget_others();
            worker.env(name, value);
        }
        worker.creation_flags(CREATE_NO_WINDOW);
    }

    fn ask_to_stop(&self, _: &Child) {
        if let Some(shared) = SHARED.get() {
            // SAFETY: an event of this process.
            unsafe { SetEvent(shared.stop.raw()) };
        }
    }

    fn watching(&self) {
        if let Some(shared) = SHARED.get() {
            shared.board.watched();
        }
    }

    /// Windows removed the hook with the worker, but the keys that it had sent
    /// down stay down (safety layer 4).
    fn cleared(&self) {
        /// Behind a lock screen nothing can be sent. The next worker tries it
        /// again.
        const PATIENCE: Duration = Duration::from_millis(300);
        let Some(shared) = SHARED.get() else {
            return;
        };
        // Windows would drop the releases and not say so.
        if look::front_is_elevated() {
            return;
        }
        let start = Instant::now();
        loop {
            let held = shared.board.held();
            if held.is_empty() || release(shared.board, &held, machine::send).is_empty() {
                return;
            }
            if start.elapsed() > PATIENCE {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn held_up_by_another(&self) -> bool {
        let board = SHARED.get().map(|shared| shared.board);
        board.is_some_and(|board| board.others_are_slow(hook::ticks()))
    }

    fn other_remappers(&self) -> Option<Vec<String>> {
        Some(super::programs::remappers())
    }

    fn at_sign_in(&self, on: Option<bool>) -> std::result::Result<bool, String> {
        super::sign_in::at_sign_in(on)
    }

    fn end_at_once(&self) -> ! {
        // SAFETY: ends this very process, without waiting for its threads.
        unsafe { TerminateProcess(GetCurrentProcess(), FAILED) };
        std::process::abort()
    }
}

/// Whether this program lies where only an administrator can change it.
fn is_protected() -> bool {
    let this = std::env::current_exe().and_then(std::fs::canonicalize);
    let folder = super::program_files().and_then(std::fs::canonicalize);
    matches!((this, folder), (Ok(this), Ok(folder)) if this.starts_with(&folder))
}

/// Without a watchdog nobody would notice if this process froze (3c). This
/// thread needs nobody else, so it also works when the loop hangs.
fn follow_the_watchdog(shared: &'static Shared) {
    let Some(watchdog) = &shared.watchdog else {
        return;
    };
    let both = [shared.stop.raw(), watchdog.raw()];
    // SAFETY: handles of this process that are never closed.
    let which = unsafe { WaitForMultipleObjects(2, both.as_ptr(), 0, INFINITE) };
    if which == WAIT_OBJECT_0 {
        if let Some(stop) = STOP.get() {
            stop();
        }
        // SAFETY: as above.
        unsafe { WaitForMultipleObjects(1, &watchdog.raw(), 0, INFINITE) };
    }
    release(shared.board, &shared.board.held(), machine::send);
    Pc.end_at_once()
}
