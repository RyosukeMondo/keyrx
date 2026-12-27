//! The thread that has the hook, and nothing else.
//!
//! Windows calls the hook on this thread, for every key of the session, and
//! everybody waits for the answer.

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use keyrx_engine::Micros;
use keyrx_host::os::{OsError, Waker};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED,
    LLKHF_LOWER_IL_INJECTED, MSG, PM_NOREMOVE, WH_KEYBOARD_LL, WM_APP, WM_KEYDOWN, WM_SYSKEYDOWN,
};

use super::{now, why};
use crate::board::Board;
use crate::front::Front;
use crate::gate::Verdict;
use crate::keys::Raw;
use crate::times::Times;

/// How long the hook thread may take for an order.
const PATIENCE: Duration = Duration::from_secs(1);

/// With this variable it says how long the hook took, whenever it is taken away.
pub const SAY_TIMES: &str = "KEYRX_TIMES";

struct Shared {
    front: Arc<Front>,
    wake: Waker,
    board: &'static Board,
}

/// Windows gives the hook no place for data of ours.
static SHARED: OnceLock<Shared> = OnceLock::new();
/// When the hook thread last handled a message.
static SIGN: AtomicU64 = AtomicU64::new(0);
/// How long the hook took to answer.
static TIMES: Times = Times::new();

struct Order {
    on: bool,
    done: SyncSender<Result<(), String>>,
}

/// The other end of the hook thread.
pub struct HookThread {
    id: u32,
    orders: Sender<Order>,
}

impl HookThread {
    /// # Errors
    ///
    /// When there is no thread for it, or one is there already.
    pub fn start(front: Arc<Front>, wake: Waker, board: &'static Board) -> Result<Self, OsError> {
        let failed = |e: String| OsError(format!("the keyboard hook cannot start: {e}"));
        if SHARED.set(Shared { front, wake, board }).is_err() {
            return Err(failed("it runs already".into()));
        }
        let (orders, taken) = channel();
        let (ready, id) = sync_channel(1);
        let thread = std::thread::Builder::new().name("hook".into());
        let thread = thread.spawn(move || run(&taken, &ready));
        thread.map_err(|e| failed(e.to_string()))?;
        let id = id.recv_timeout(PATIENCE);
        let id = id.map_err(|e| failed(e.to_string()))?;
        SIGN.store(now(), Ordering::Release);
        Ok(Self { id, orders })
    }

    /// Sets the hook or takes it away.
    ///
    /// # Errors
    ///
    /// When Windows refuses, or the thread does not answer.
    pub fn set(&self, on: bool) -> Result<(), OsError> {
        if !on && std::env::var_os(SAY_TIMES).is_some() {
            eprintln!("keyrx: hook: {}", TIMES.say());
        }
        let (done, is_done) = sync_channel(1);
        let given = self.orders.send(Order { on, done });
        self.nudge();
        let answer = given
            .map_err(|e| e.to_string())
            .and_then(|()| is_done.recv_timeout(PATIENCE).map_err(|e| e.to_string()));
        answer
            .and_then(|done| done)
            .map_err(|e| OsError(format!("Windows refuses the keyboard hook: {e}")))
    }

    fn nudge(&self) {
        nudge(self.id);
    }

    #[must_use]
    pub fn id(&self) -> u32 {
        self.id
    }
}

/// Asks the hook thread for a sign of life. It never waits.
pub fn nudge(id: u32) {
    // SAFETY: only posts a message; a thread that is gone gives an error.
    unsafe { PostThreadMessageW(id, WM_APP, 0, 0) };
}

/// When the hook thread last gave a sign of life; 0: there is none. While it
/// waits for the hook of another program it is alive.
#[must_use]
pub fn sign() -> Micros {
    /// Windows itself waits for no hook as long as this.
    const PATIENCE: u32 = 10_000;
    let out = SHARED.get().and_then(|s| s.board.with_others(ticks()));
    if out.is_some_and(|since| since < PATIENCE) {
        return now();
    }
    SIGN.load(Ordering::Acquire)
}

fn run(orders: &Receiver<Order>, ready: &SyncSender<u32>) {
    let mut hook: HHOOK = null_mut();
    // SAFETY: a plain message loop of this thread. Peeking makes its queue, so
    // no message can come too early. Windows removes the hook with the thread.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        PeekMessageW(&mut message, null_mut(), 0, 0, PM_NOREMOVE);
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let _ = ready.send(GetCurrentThreadId());
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            super::fault::at("hook-thread");
            SIGN.store(now(), Ordering::Release);
            lose(hook);
            while let Ok(order) = orders.try_recv() {
                let _ = order.done.send(set(&mut hook, order.on));
            }
        }
    }
}

/// Only for a trial: the hook goes and nobody is told, as Windows does it. Once.
fn lose(hook: HHOOK) {
    static LOST: AtomicBool = AtomicBool::new(false);
    if !hook.is_null() && super::fault::is_asked("lose-hook") && !LOST.swap(true, Ordering::Relaxed)
    {
        // SAFETY: a hook of this thread.
        unsafe { UnhookWindowsHookEx(hook) };
    }
}

fn set(hook: &mut HHOOK, on: bool) -> Result<(), String> {
    // SAFETY: `on_key` has the signature Windows asks for and stays loaded as
    // long as the process; the hook is removed once.
    unsafe {
        if on && hook.is_null() {
            let module = GetModuleHandleW(std::ptr::null());
            *hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0);
            if hook.is_null() {
                return Err(why().to_string());
            }
        } else if !on && !hook.is_null() {
            // An error means that Windows had removed it.
            UnhookWindowsHookEx(*hook);
            *hook = null_mut();
        }
    }
    Ok(())
}

unsafe extern "system" fn on_key(code: i32, message: WPARAM, info: LPARAM) -> LRESULT {
    const STOP: LRESULT = 1;
    if code == HC_ACTION as i32 {
        let began = now();
        // SAFETY: for HC_ACTION Windows passes a pointer to this structure.
        let verdict = look(unsafe { &*(info as *const KBDLLHOOKSTRUCT) }, message);
        TIMES.note(now() - began);
        if verdict == Verdict::Stop {
            return STOP;
        }
    }
    // Other programs with a hook get the key now, one after the other, and this
    // thread waits for them.
    let board = SHARED.get().map(|shared| shared.board);
    let out = board.filter(|board| board.hand_on(ticks()));
    // SAFETY: hands on exactly what was received.
    let answer = unsafe { CallNextHookEx(null_mut(), code, message, info) };
    if let Some(board) = out {
        board.back(ticks());
    }
    answer
}

/// Milliseconds since the computer started: the watchdog has the same clock.
#[must_use]
pub fn ticks() -> u32 {
    // SAFETY: only asks for a number.
    (unsafe { GetTickCount64() } & 0xFFFF_FFFF) as u32
}

/// Windows waits 300 ms for all hooks together (seen in Windows 11,
/// `docs/rebuild/29-windows-host.md`), then the programs get the key, and a hook
/// that was not asked yet hears of it later or never. Saying so a little too
/// early does no harm: the key passes then. More than a minute is no real time.
fn is_late(age: u32) -> bool {
    (250..60_000).contains(&age)
}

fn look(key: &KBDLLHOOKSTRUCT, message: WPARAM) -> Verdict {
    let Some(shared) = SHARED.get() else {
        return Verdict::Pass;
    };
    super::fault::at("hook");
    let raw = Raw {
        scan: key.scanCode,
        vk: key.vkCode,
        extended: key.flags & LLKHF_EXTENDED != 0,
        down: matches!(u32::try_from(message), Ok(WM_KEYDOWN | WM_SYSKEYDOWN)),
        injected: key.flags & (LLKHF_INJECTED | LLKHF_LOWER_IL_INJECTED) != 0,
        extra: key.dwExtraInfo,
        late: is_late(ticks().wrapping_sub(key.time)),
        time: key.time,
    };
    let verdict = shared.front.see(&raw, now, super::machine::ask_for_release);
    if verdict == Verdict::Stop {
        (shared.wake)();
    }
    verdict
}
