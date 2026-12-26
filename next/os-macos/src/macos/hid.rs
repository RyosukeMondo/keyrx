//! The keyboards in the registry of macOS, and what their keys mean.
//!
//! `UserKeyMapping` is what `hidutil property --set` changes. It is for this
//! start of the computer only and needs no permission.

use std::ffi::c_void;
use std::ptr::{null, NonNull};

use objc2_core_foundation::{
    kCFRunLoopCommonModes, CFArray, CFDictionary, CFNumber, CFRetained, CFRunLoop, CFRunLoopSource,
    CFString, CFType,
};

use super::ffi;
use crate::borrow::{borrowed, returned, Mapped, Pair};
use crate::keys::Meaning;
use crate::machine::Codes;
use crate::roster::Plugged;

const MAPPING: &str = "UserKeyMapping";
const FROM: &str = "HIDKeyboardModifierMappingSrc";
const TO: &str = "HIDKeyboardModifierMappingDst";
/// What the System Settings set for a keyboard.
const MODIFIERS: &str = "HIDKeyboardModifierMappingPairs";

/// "Generic Desktop", "Keyboard".
const KEYBOARD: (u32, u32) = (1, 6);
/// Apple by USB and by Bluetooth. A built-in keyboard says 0.
const APPLE: [i64; 3] = [0x05AC, 0x004C, 0];

type Pairs = CFArray<CFDictionary<CFString, CFNumber>>;

/// A service does not keep its client alive, and is of no use without it.
struct Service {
    service: CFRetained<ffi::Service>,
    _client: CFRetained<ffi::Client>,
}

/// Takes over an object that a function named "Copy" or "Create" gave.
fn owned<T: objc2_core_foundation::Type>(object: *mut T) -> Option<CFRetained<T>> {
    // SAFETY: only used for such functions, which give one reference away.
    NonNull::new(object).map(|object| unsafe { CFRetained::from_raw(object) })
}

/// Every sensor, button and keyboard. Asks for no permission and opens nothing.
fn services() -> Vec<Service> {
    // SAFETY: a plain call.
    let client = owned(unsafe { ffi::IOHIDEventSystemClientCreateSimpleClient(null()) });
    let Some(client) = client else {
        return Vec::new();
    };
    // SAFETY: the client lives.
    let services = owned(unsafe { ffi::IOHIDEventSystemClientCopyServices(&client) });
    let Some(services) = services else {
        return Vec::new();
    };
    // SAFETY: it is a list of service clients.
    let services = unsafe { services.cast_unchecked::<CFType>() }.to_vec();
    let service = |service| Service {
        service,
        _client: client.clone(),
    };
    services.into_iter().map(service).collect()
}

fn attached() -> Vec<Service> {
    let mut services = services();
    services.retain(Service::is_keyboard);
    services
}

impl Service {
    fn is_keyboard(&self) -> bool {
        let (page, usage) = KEYBOARD;
        // SAFETY: a service client, whose client lives.
        unsafe { ffi::IOHIDServiceClientConformsTo(&self.service, page, usage) != 0 }
    }

    fn property(&self, name: &str) -> Option<CFRetained<CFType>> {
        let name = CFString::from_str(name);
        // SAFETY: a service client and a text, which live until it returns.
        owned(unsafe { ffi::IOHIDServiceClientCopyProperty(&self.service, &name) })
    }

    fn text(&self, name: &str) -> Option<String> {
        let text = self
            .property(name)?
            .downcast::<CFString>()
            .ok()?
            .to_string();
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    }

    fn number(&self, name: &str) -> Option<i64> {
        self.property(name)?.downcast::<CFNumber>().ok()?.as_i64()
    }

    /// The number that its events have, too.
    fn id(&self) -> u64 {
        // SAFETY: a service client; the number belongs to it.
        let id = unsafe { ffi::IOHIDServiceClientGetRegistryID(&self.service).as_ref() };
        let id = id.and_then(CFNumber::as_i64);
        id.map_or(0, i64::cast_unsigned)
    }

    fn pairs(&self, name: &str) -> Vec<Pair> {
        let list = self
            .property(name)
            .and_then(|p| p.downcast::<CFArray>().ok());
        let Some(list) = list else {
            return Vec::new();
        };
        // SAFETY: what is in it is checked below.
        let list = unsafe { list.cast_unchecked::<CFType>() }.to_vec();
        let pair = |one: CFRetained<CFType>| {
            let one = one.downcast::<CFDictionary>().ok()?;
            // SAFETY: the keys are texts by the manual (TN2450), and the values
            // are checked.
            let one = unsafe { one.cast_unchecked::<CFString, CFType>() };
            let number = |key| {
                let value = one.get(&CFString::from_static_str(key))?;
                value.downcast::<CFNumber>().ok()?.as_i64()
            };
            Some((number(FROM)?.cast_unsigned(), number(TO)?.cast_unsigned()))
        };
        list.into_iter().filter_map(pair).collect()
    }

    fn mapped(&self) -> Mapped {
        let modifiers = self.pairs(MODIFIERS).into_iter();
        let changed = modifiers.filter(|(from, to)| from != to);
        Mapped {
            pairs: self.pairs(MAPPING),
            modifiers: changed.map(|(from, _)| from).collect(),
        }
    }

    /// `false`: macOS refused.
    fn map(&self, pairs: &[Pair]) -> bool {
        let pairs = list_of(pairs);
        let name = CFString::from_static_str(MAPPING);
        // SAFETY: a service client, and objects that live until it returns.
        unsafe { ffi::IOHIDServiceClientSetProperty(&self.service, &name, pairs.as_ref()) != 0 }
    }

    fn is_apple(&self) -> bool {
        APPLE.contains(&self.number("VendorID").unwrap_or(0))
    }

    fn plugged(&self, meaning: Meaning) -> Plugged {
        let product = self.text("Product");
        let mut names = vec![product.unwrap_or_else(|| "Keyboard".into())];
        names.extend(self.text("SerialNumber"));
        // Where it is plugged in: the same for the same socket.
        let place = self.number("LocationID").filter(|place| *place != 0);
        names.extend(place.map(|place| format!("location-{place:08x}")));
        Plugged {
            sender: self.id(),
            names,
            meaning,
        }
    }
}

fn list_of(pairs: &[Pair]) -> CFRetained<Pairs> {
    let keys = [FROM, TO].map(CFString::from_static_str);
    let one = |(from, to): &Pair| {
        let numbers = [from, to].map(|n| CFNumber::new_i64(n.cast_signed()));
        CFDictionary::from_slices(&[&*keys[0], &*keys[1]], &[&*numbers[0], &*numbers[1]])
    };
    let all: Vec<_> = pairs.iter().map(one).collect();
    CFArray::from_retained_objects(&all)
}

/// See [`crate::machine::Machine::keyboards`]. A keyboard is only touched if
/// something is different.
#[must_use]
pub fn keyboards(codes: &Codes) -> Vec<Plugged> {
    let look = |service: &Service| {
        let (now, pc) = (service.mapped(), !service.is_apple());
        let nothing = Meaning {
            pc,
            ..Meaning::default()
        };
        let (pairs, meaning) = match codes {
            Codes::Untouched => return service.plugged(nothing),
            Codes::Borrowed(on) if on.contains(&service.id()) => borrowed(&now, pc),
            Codes::Own | Codes::Borrowed(_) => (returned(&now), nothing),
        };
        let done = pairs == now.pairs || service.map(&pairs);
        service.plugged(if done { meaning } else { nothing })
    };
    attached().iter().map(look).collect()
}

/// `plugged` is called on this thread, whose run loop has to run, whenever a
/// keyboard may have come or gone. `false`: macOS refused.
pub fn follow(plugged: impl Fn() + 'static) -> bool {
    let context: *mut c_void = Box::into_raw(Box::new(Followed(Box::new(plugged)))).cast();
    let class = c"IOHIDEventService".as_ptr();
    // SAFETY: the port and the context stay as long as the process; each
    // dictionary is given away to the call.
    unsafe {
        let port = ffi::IONotificationPortCreate(0);
        let source = ffi::IONotificationPortGetRunLoopSource(port).cast::<CFRunLoopSource>();
        let (Some(run_loop), Some(source)) = (CFRunLoop::current(), source.as_ref()) else {
            return false;
        };
        run_loop.add_source(Some(source), kCFRunLoopCommonModes);
        for kind in [c"IOServiceMatched", c"IOServiceTerminate"] {
            let mut iterator = 0;
            let done = ffi::IOServiceAddMatchingNotification(
                port,
                kind.as_ptr(),
                ffi::IOServiceMatching(class),
                on_change,
                context,
                &raw mut iterator,
            );
            if done != ffi::SUCCESS {
                return false;
            }
            // It tells only after everything that is there now was asked for.
            drain(iterator);
        }
    }
    true
}

struct Followed(Box<dyn Fn()>);

fn drain(iterator: u32) {
    // SAFETY: an iterator of this process; each object is given back once.
    unsafe {
        loop {
            let object = ffi::IOIteratorNext(iterator);
            if object == 0 {
                return;
            }
            ffi::IOObjectRelease(object);
        }
    }
}

unsafe extern "C" fn on_change(context: *mut c_void, iterator: u32) {
    drain(iterator);
    // SAFETY: made by `follow` and never freed.
    let followed = unsafe { &*context.cast_const().cast::<Followed>() };
    (followed.0)();
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    /// Only asks. A Mac without a keyboard has other services (sensors,
    /// buttons), which answer the same questions.
    #[test]
    fn services_answer_without_a_permission_as_long_as_they_are_held() {
        let mut all = services();
        assert!(!all.is_empty(), "nothing to ask");
        // Each has to work without the others.
        while let Some(service) = all.pop() {
            let said = service.plugged(Meaning::default());
            assert!(said.sender != 0 && !said.names.is_empty());
            assert!(service.mapped().pairs.len() < 100);
            service.is_apple();
        }
        for keyboard in keyboards(&Codes::Untouched) {
            assert!(keyboard.sender != 0);
        }
    }

    #[test]
    fn pairs_are_what_the_manual_wants() {
        let list = list_of(&[(0x7_0000_0039, 0x7_0000_006F)]);
        let one = list.get(0).unwrap();
        let of = |key| one.get(&CFString::from_static_str(key)).unwrap().as_i64();
        assert_eq!(
            (of(FROM), of(TO)),
            (Some(0x7_0000_0039), Some(0x7_0000_006F))
        );
    }
}
