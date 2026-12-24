//! The low-level keyboard hook.

use std::cell::RefCell;
use std::ptr::null_mut;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION,
    KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, MSG, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_SYSKEYDOWN,
};

use super::{Clock, Mode, Named};
use crate::correlator::Correlator;
use crate::pair::Hooked;
use crate::stroke::Stroke;
use crate::swallow::{Act, Swallow};
use crate::Micros;

/// Everything the hook needs; lives on the thread of the hook.
pub struct Side {
    clock: Clock,
    wait: Option<Micros>,
    swallow: Swallow,
    names: Receiver<Named>,
    correlator: Correlator,
    again: Sender<Stroke>,
    stop: Sender<()>,
    /// Marks of a driver, by order of appearance.
    tags: Vec<usize>,
    seen: Vec<Hooked>,
}

thread_local! {
    static SIDE: RefCell<Option<Side>> = const { RefCell::new(None) };
}

impl Side {
    pub fn new(
        clock: Clock,
        mode: Mode,
        length: Duration,
        names: Receiver<Named>,
        again: Sender<Stroke>,
        stop: Sender<()>,
    ) -> Self {
        let end = clock.now() + u64::try_from(length.as_micros()).unwrap_or(0);
        Self {
            clock,
            wait: match mode {
                Mode::Wait(limit) => Some(limit),
                _ => None,
            },
            swallow: Swallow::new((mode == Mode::Swallow).then_some(end)),
            names,
            correlator: Correlator::default(),
            again,
            stop,
            tags: Vec::new(),
            seen: Vec::with_capacity(16_384),
        }
    }

    /// Returns whether to stop the key.
    fn stroke(&mut self, stroke: Stroke, extra: usize) -> bool {
        let at = self.clock.now();
        let act = self.swallow.act(at, stroke);
        let named_after = self.wait.and_then(|limit| self.wait_for(at, limit, stroke));
        let tag = (extra != 0).then(|| self.tag(extra));
        let swallowed = act == Act::Resend;
        self.seen.push(Hooked {
            at,
            stroke,
            swallowed,
            named_after,
            tag,
        });
        if act == Act::Quit {
            let _ = self.stop.send(());
        }
        swallowed && self.again.send(stroke).is_ok()
    }

    /// Spins instead of sleeping: a sleep on Windows is far coarser than what
    /// is measured here.
    fn wait_for(&mut self, start: Micros, limit: Micros, stroke: Stroke) -> Option<Micros> {
        loop {
            for (at, raw, device) in self.names.try_iter() {
                self.correlator.raw(at, raw, device);
            }
            let now = self.clock.now();
            if self.correlator.device(now, stroke).is_some() {
                return Some(now - start);
            }
            if now - start >= limit {
                self.correlator.guess(now, stroke);
                return None;
            }
            std::hint::spin_loop();
        }
    }

    fn tag(&mut self, extra: usize) -> u16 {
        let at = self.tags.iter().position(|t| *t == extra);
        let at = at.unwrap_or_else(|| {
            self.tags.push(extra);
            self.tags.len() - 1
        });
        u16::try_from(at).unwrap_or(u16::MAX)
    }
}

/// Runs until `WM_QUIT`; gives back what was seen and what is still held.
pub fn listen(side: Side, ready: &dyn Fn(Result<(), String>)) -> (Vec<Hooked>, Vec<Stroke>) {
    SIDE.with(|s| *s.borrow_mut() = Some(side));
    // SAFETY: `on_key` has the signature Windows asks for and stays loaded; the
    // hook is removed before this function returns.
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), module, 0);
        if hook.is_null() {
            let why = std::io::Error::last_os_error();
            ready(Err(format!("Windows refused the keyboard hook: {why}")));
            return (Vec::new(), Vec::new());
        }
        ready(Ok(()));
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {}
        UnhookWindowsHookEx(hook);
    }
    let side = SIDE.with(|s| s.borrow_mut().take());
    side.map_or_else(Default::default, |side| {
        let held = side.swallow.held().to_vec();
        (side.seen, held)
    })
}

unsafe extern "system" fn on_key(code: i32, message: WPARAM, info: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for HC_ACTION Windows passes a pointer to this structure.
        let key = unsafe { &*(info as *const KBDLLHOOKSTRUCT) };
        if key.flags & LLKHF_INJECTED == 0 && stops(key, message) {
            return 1;
        }
    }
    // SAFETY: hands on exactly what was received.
    unsafe { CallNextHookEx(null_mut(), code, message, info) }
}

fn stops(key: &KBDLLHOOKSTRUCT, message: WPARAM) -> bool {
    let down = matches!(u32::try_from(message), Ok(WM_KEYDOWN | WM_SYSKEYDOWN));
    let extended = key.flags & LLKHF_EXTENDED != 0;
    let Some(stroke) = Stroke::from_hook(key.scanCode, extended, down) else {
        return false;
    };
    SIDE.with(|side| {
        // Taken already means Windows called again from within: let it pass.
        let Ok(mut side) = side.try_borrow_mut() else {
            return false;
        };
        side.as_mut()
            .is_some_and(|side| side.stroke(stroke, key.dwExtraInfo))
    })
}
