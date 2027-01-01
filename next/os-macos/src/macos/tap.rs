//! The event tap and its thread.

use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::mpsc::channel;
use std::sync::Arc;

use keyrx_host::os::{OsError, Waker};
use objc2_core_foundation::{
    kCFRunLoopCommonModes, CFMachPort, CFRetained, CFRunLoop, CFRunLoopSource,
};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventTapProxy, CGEventType,
};

use super::{event, look, now, prepare};
use crate::front::Front;
use crate::gate::Verdict;

pub const NOT_ALLOWED: &str =
    "macOS does not allow keyrx to change keys yet: System Settings, Privacy & Security, \
     Accessibility, allow the keyrx service. Leave the keyboard idle. If needed retry from the K menu";

/// What the tap needs. It stays as long as the process, since macOS may still
/// call when the tap is gone.
struct Context {
    front: Arc<Front>,
    wake: Waker,
}

struct Port {
    port: CFRetained<CFMachPort>,
    source: CFRetained<CFRunLoopSource>,
}

pub struct Tap {
    context: &'static Context,
    run_loop: CFRetained<CFRunLoop>,
    port: Option<Port>,
}

/// A run loop may be used from every thread (`CFRunLoop.h`).
struct Loop(CFRetained<CFRunLoop>);
// SAFETY: as above.
unsafe impl Send for Loop {}

impl Tap {
    /// Starts the thread. It listens to nothing yet, but hears of keyboards.
    ///
    /// # Errors
    ///
    /// When macOS gives no thread.
    pub fn start(front: Arc<Front>, wake: Waker) -> Result<Self, OsError> {
        let context: &'static Context = Box::leak(Box::new(Context { front, wake }));
        let (tell, told) = channel();
        let run = move || {
            prepare::hurry();
            // The run loop ends without a source, so this one stays for ever.
            let plugged = || {
                context.front.plugged();
                (context.wake)();
            };
            if super::hid::follow(plugged) {
                let _ = tell.send(CFRunLoop::current().map(Loop));
                CFRunLoop::run();
            }
        };
        let thread = std::thread::Builder::new().name("tap".into()).spawn(run);
        let failed = |why: String| OsError(format!("keyrx cannot start: {why}"));
        thread.map_err(|e| failed(e.to_string()))?;
        let run_loop = told.recv().ok().flatten();
        let run_loop = run_loop.ok_or_else(|| failed("macOS says nothing of keyboards".into()))?;
        Ok(Self {
            context,
            run_loop: run_loop.0,
            port: None,
        })
    }

    /// # Errors
    ///
    /// When the user has not allowed it.
    pub fn set(&mut self, on: bool) -> Result<(), OsError> {
        // SAFETY: a constant of the system.
        let mode = unsafe { kCFRunLoopCommonModes };
        if !on {
            if let Some(Port { port, source }) = self.port.take() {
                CGEvent::tap_enable(&port, false);
                self.run_loop.remove_source(Some(&source), mode);
                port.invalidate();
            }
            return Ok(());
        }
        if let Some(Port { port, .. }) = &self.port {
            CGEvent::tap_enable(port, true);
            return Ok(());
        }
        // Without the permission macOS would ask the user for it.
        if !look::is_allowed() {
            return Err(OsError(NOT_ALLOWED.into()));
        }
        let refused = || OsError("macOS gives no event tap".into());
        // SAFETY: the function has the type that is asked for, and the context
        // is never freed.
        let port = unsafe {
            CGEvent::tap_create(
                CGEventTapLocation::SessionEventTap,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::Default,
                event::mask(),
                Some(on_event),
                std::ptr::from_ref(self.context).cast_mut().cast(),
            )
        };
        let port = port.ok_or_else(refused)?;
        let source = CFMachPort::new_run_loop_source(None, Some(&port), 0).ok_or_else(refused)?;
        self.run_loop.add_source(Some(&source), mode);
        CGEvent::tap_enable(&port, true);
        self.port = Some(Port { port, source });
        Ok(())
    }

    /// `true` also if none is wanted.
    #[must_use]
    pub fn works(&self) -> bool {
        let port = self.port.as_ref();
        port.is_none_or(|port| CGEvent::tap_is_enabled(&port.port))
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        let _ = self.set(false);
    }
}

/// Null: nobody else gets the event.
unsafe extern "C-unwind" fn on_event(
    _: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    context: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: it was given to `tap_create` and is never freed.
    let context = unsafe { &*context.cast_const().cast::<Context>() };
    // SAFETY: macOS gives an event that lives until this returns.
    let passes = see(context, kind, unsafe { event.as_ref() });
    if passes {
        event.as_ptr()
    } else {
        std::ptr::null_mut()
    }
}

/// `false`: it is stopped.
fn see(context: &Context, kind: CGEventType, event: &CGEvent) -> bool {
    if matches!(
        kind,
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput
    ) {
        // The loop switches it on again. If the loop hangs, nobody does, and
        // the keys belong to the person.
        context.front.was_switched_off();
        (context.wake)();
        return true;
    }
    if event::MOUSE.contains(&kind) {
        // Another program knows itself what it wants to be held.
        if event::is_by_program(event) {
            return true;
        }
        let said = CGEvent::flags(Some(event)).0;
        let flags = context.front.flags(said);
        if flags != said {
            CGEvent::set_flags(Some(event), CGEventFlags(flags));
        }
        return true;
    }
    let Some(raw) = event::read(kind, event) else {
        return true;
    };
    let passes = context.front.see(&raw, now) == Verdict::Pass;
    if !passes {
        (context.wake)();
    }
    passes
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::gate::Stroke;
    use crate::keys::Place;
    use crate::roster::Slot;
    use objc2_core_foundation::CGPoint;
    use objc2_core_graphics::{CGEventField, CGMouseButton};
    use std::sync::atomic::{AtomicU32, Ordering};

    fn context(woken: &Arc<AtomicU32>) -> Context {
        let woken = Arc::clone(woken);
        let front = Arc::new(Front::default());
        front.lock().gate.take(Slot(0), []);
        Context {
            front,
            wake: Arc::new(move || {
                woken.fetch_add(1, Ordering::Relaxed);
            }),
        }
    }

    /// As from a keyboard. It is only given to the function, never sent.
    fn from_a_keyboard(code: u16, down: bool) -> CFRetained<CGEvent> {
        let event = CGEvent::new_keyboard_event(None, code, down).unwrap();
        CGEvent::set_integer_value_field(Some(&event), CGEventField(41), 0);
        event
    }

    fn call(context: &Context, event: &CGEvent) -> bool {
        let kind = CGEvent::r#type(Some(event));
        let this = std::ptr::from_ref(context).cast_mut().cast();
        // SAFETY: both live longer than the call; the first one is not used.
        let back = unsafe { on_event(std::ptr::null_mut(), kind, event.into(), this) };
        !back.is_null()
    }

    #[test]
    fn a_key_of_a_taken_keyboard_is_stopped_and_wakes_the_loop() {
        let woken = Arc::default();
        let context = context(&woken);
        assert!(!call(&context, &from_a_keyboard(0, true)));
        assert!(!call(&context, &from_a_keyboard(0, false)));
        assert_eq!(woken.load(Ordering::Relaxed), 2);
        let strokes = context.front.lock().gate.fetch();
        let said = |s: &Stroke| (s.place, s.down);
        let said: Vec<_> = strokes.iter().map(said).collect();
        assert_eq!(said, [(Place(0), true), (Place(0), false)]);
    }

    #[test]
    fn what_keyrx_sends_passes() {
        let context = context(&Arc::default());
        let press = crate::machine::Press {
            place: Place(0),
            down: true,
            again: false,
            flags: 0,
            layout: 0,
        };
        assert!(call(&context, &event::write(&press, None).unwrap()));
        assert!(!context.front.lock().gate.has_strokes());
    }

    #[test]
    fn a_click_has_the_modifiers_that_rules_make() {
        let context = context(&Arc::default());
        context.front.hold(0x10_0008);
        let nowhere = CGPoint { x: 0.0, y: 0.0 };
        let kind = CGEventType::LeftMouseDown;
        let click = CGEvent::new_mouse_event(None, kind, nowhere, CGMouseButton::Left).unwrap();
        let shift = CGEventFlags(0x2_0002);
        for (program, flags) in [(0, 0x10_0008), (4711, shift.0)] {
            CGEvent::set_integer_value_field(Some(&click), CGEventField(41), program);
            CGEvent::set_flags(Some(&click), shift);
            assert!(call(&context, &click));
            assert_eq!(CGEvent::flags(Some(&click)).0 & 0x1E_207F, flags);
        }
    }

    #[test]
    fn a_tap_that_was_switched_off_is_told_to_the_loop() {
        let woken = Arc::default();
        let context = context(&woken);
        let event = from_a_keyboard(0, true);
        assert!(see(&context, CGEventType::TapDisabledByTimeout, &event));
        assert!(context.front.lock().lost_sight);
        assert_eq!(context.front.times_switched_off(), 1);
        assert_eq!(woken.load(Ordering::Relaxed), 1);
    }
}
