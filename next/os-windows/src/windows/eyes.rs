//! A window that nobody ever sees. Windows tells it when the screen is locked,
//! another user takes over, the computer sleeps, keyboards come and go or the user
//! signs out.

use std::ptr::{null, null_mut};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use keyrx_host::os::{OsError, Waker};
use keyrx_host::session::{Presence, TellPresence};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
    DBT_DEVNODES_CHANGED, EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_FOREGROUND, MSG,
    PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, WINEVENT_OUTOFCONTEXT, WM_DEVICECHANGE, WM_ENDSESSION,
    WM_POWERBROADCAST, WM_WTSSESSION_CHANGE, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_POPUP, WTS_CONSOLE_CONNECT, WTS_CONSOLE_DISCONNECT, WTS_REMOTE_CONNECT,
    WTS_REMOTE_DISCONNECT, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
};

use super::look::{desktop_is_there, front_is_elevated, is_locked};
use super::wide;
use crate::front::Front;
use crate::sight::{News, Sight};

struct Eyes {
    front: Arc<Front>,
    wake: Waker,
    /// Asks the service to end, and waits a moment for it.
    end: Box<dyn Fn() + Send + Sync>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    sight: Sight,
    tell: Option<TellPresence>,
    told: Option<Presence>,
}

/// Windows gives its calls no place for data of ours.
static EYES: OnceLock<Eyes> = OnceLock::new();

impl State {
    fn tell(&mut self) {
        let now = self.sight.presence();
        if self.told == Some(now) {
            return;
        }
        if let Some(tell) = &self.tell {
            tell(now);
            self.told = Some(now);
        }
    }
}

impl Eyes {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn hear(&self, news: &[News]) {
        let mut state = self.state();
        let changed = news.iter().filter(|news| state.sight.hear(**news)).count();
        if changed == 0 {
            return;
        }
        state.tell();
        self.front.out_of_sight(state.sight.is_blind());
        drop(state);
        (self.wake)();
    }
}

/// Starts to watch what hides keys from the hook. `end` is called when the
/// user signs out or the computer is switched off.
///
/// # Errors
///
/// When there is no thread or window for it. Keys could stay down then.
pub fn watch_keys(
    front: Arc<Front>,
    wake: Waker,
    end: Box<dyn Fn() + Send + Sync>,
) -> Result<(), OsError> {
    let failed = |e: String| OsError(format!("the lock screen cannot be watched: {e}"));
    let state = Mutex::default();
    let eyes = Eyes {
        front,
        wake,
        end,
        state,
    };
    if EYES.set(eyes).is_err() {
        return Err(failed("it is watched already".into()));
    }
    let (ready, is_ready) = sync_channel(1);
    let thread = std::thread::Builder::new().name("eyes".into());
    let thread = thread.spawn(move || run(&ready));
    thread.map_err(|e| failed(e.to_string()))?;
    let answer = is_ready.recv_timeout(Duration::from_secs(5));
    answer
        .map_err(|e| failed(e.to_string()))?
        .map_err(|e| failed(e.to_string()))
}

/// Tells of the person from now on. [`watch_keys`] comes first.
pub fn watch(tell: TellPresence) {
    if let Some(eyes) = EYES.get() {
        let mut state = eyes.state();
        state.tell = Some(tell);
        state.tell();
    }
}

fn run(ready: &SyncSender<std::io::Result<()>>) {
    // SAFETY: a window of this thread and its plain message loop; all texts
    // end with zero and live until the calls return.
    unsafe {
        let window = match window() {
            Ok(window) => window,
            Err(e) => {
                let _ = ready.send(Err(e));
                return;
            }
        };
        // Without these two something is missed, but the desktop is seen.
        WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION);
        for event in [EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_DESKTOPSWITCH] {
            let how = WINEVENT_OUTOFCONTEXT;
            SetWinEventHook(event, event, null_mut(), Some(on_event), 0, 0, how);
        }
        look(&[News::Locked(is_locked())]);
        let _ = ready.send(Ok(()));
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
}

/// # Safety
///
/// Only for the thread that handles its messages.
unsafe fn window() -> std::io::Result<HWND> {
    let name = wide("keyrx-eyes");
    // SAFETY: the structures and texts live until the calls return.
    unsafe {
        let module = GetModuleHandleW(null());
        let mut class: WNDCLASSW = std::mem::zeroed();
        class.lpfnWndProc = Some(on_message);
        class.hInstance = module;
        class.lpszClassName = name.as_ptr();
        RegisterClassW(&class);
        // Never shown. Not one "for messages only": those are not told that the
        // user signs out.
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            name.as_ptr(),
            name.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            module,
            null(),
        );
        if window.is_null() {
            return Err(super::why());
        }
        Ok(window)
    }
}

/// What can be asked at any time comes with every message.
/// Says whether the window in front takes no keys.
pub fn look(news: &[News]) -> bool {
    let elevated = front_is_elevated();
    if let Some(eyes) = EYES.get() {
        let desktop = News::Desktop(desktop_is_there());
        eyes.hear(&[news, &[desktop, News::Elevated(elevated)]].concat());
    }
    elevated
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    what: WPARAM,
    more: LPARAM,
) -> LRESULT {
    let what_happened = u32::try_from(what).unwrap_or(0);
    if (message, what_happened) == (WM_DEVICECHANGE, DBT_DEVNODES_CHANGED) {
        super::drivers::changed();
    }
    let news = match (message, what_happened) {
        (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK) => Some(News::Locked(Some(true))),
        (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK) => Some(News::Locked(Some(false))),
        (WM_WTSSESSION_CHANGE, WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT) => {
            Some(News::Connected(false))
        }
        (WM_WTSSESSION_CHANGE, WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT) => {
            Some(News::Connected(true))
        }
        (WM_POWERBROADCAST, PBT_APMSUSPEND) => Some(News::Asleep(true)),
        (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC) => Some(News::Asleep(false)),
        (WM_ENDSESSION, 1..) => {
            if let Some(eyes) = EYES.get() {
                (eyes.end)();
            }
            None
        }
        _ => None,
    };
    if let Some(news) = news {
        look(&[news]);
    }
    // SAFETY: hands on exactly what was received.
    unsafe { DefWindowProcW(window, message, what, more) }
}

unsafe extern "system" fn on_event(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    look(&[]);
}
