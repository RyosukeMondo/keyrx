//! What the crates for macOS do not have, as the headers of the SDK say it.

use std::ffi::{c_char, c_int, c_void};

use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFNumber, CFString, CFType};

/// `IOHIDEventSystemClientRef` and `IOHIDServiceClientRef` are objects of Core
/// Foundation, so they are held as such.
pub type Client = CFType;
pub type Service = CFType;

/// `kIOHIDParamConnectType` and `kIOHIDCapsLockState`.
pub const PARAM_CONNECT: u32 = 1;
pub const CAPS_LOCK_STATE: c_int = 1;
pub const SUCCESS: c_int = 0;

/// A program, as Carbon numbers it.
#[repr(C)]
#[derive(Default)]
pub struct Psn {
    pub high: u32,
    pub low: u32,
}

pub type Matched = unsafe extern "C" fn(context: *mut c_void, iterator: u32);

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    // IOKit/hidsystem/IOHIDEventSystemClient.h, IOHIDServiceClient.h
    pub fn IOHIDEventSystemClientCreateSimpleClient(allocator: *const c_void) -> *mut Client;
    pub fn IOHIDEventSystemClientCopyServices(client: &Client) -> *mut CFArray;
    pub fn IOHIDServiceClientSetProperty(
        service: &Service,
        key: &CFString,
        property: &CFType,
    ) -> u8;
    pub fn IOHIDServiceClientCopyProperty(service: &Service, key: &CFString) -> *mut CFType;
    pub fn IOHIDServiceClientGetRegistryID(service: &Service) -> *const CFNumber;
    pub fn IOHIDServiceClientConformsTo(service: &Service, page: u32, usage: u32) -> c_int;

    // IOKit/hidsystem/IOHIDLib.h
    pub fn IOHIDGetModifierLockState(handle: u32, selector: c_int, state: *mut bool) -> c_int;
    pub fn IOHIDSetModifierLockState(handle: u32, selector: c_int, state: bool) -> c_int;

    // IOKit/IOKitLib.h
    pub fn IOServiceMatching(name: *const c_char) -> *mut CFDictionary;
    pub fn IOServiceGetMatchingService(port: u32, matching: *mut CFDictionary) -> u32;
    pub fn IOServiceOpen(service: u32, task: u32, kind: u32, connect: *mut u32) -> c_int;
    pub fn IOObjectRelease(object: u32) -> c_int;
    pub fn IOIteratorNext(iterator: u32) -> u32;
    pub fn IONotificationPortCreate(port: u32) -> *mut c_void;
    pub fn IONotificationPortGetRunLoopSource(port: *mut c_void) -> *mut c_void;
    pub fn IOServiceAddMatchingNotification(
        port: *mut c_void,
        kind: *const c_char,
        matching: *mut CFDictionary,
        callback: Matched,
        context: *mut c_void,
        iterator: *mut u32,
    ) -> c_int;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    /// Whether this program may change keys. It shows no window.
    pub fn AXIsProcessTrusted() -> u8;
    pub static kAXTrustedCheckOptionPrompt: &'static CFString;
    pub fn AXIsProcessTrustedWithOptions(options: &CFDictionary<CFString, CFBoolean>) -> u8;
    /// Old, but the only way that needs neither a permission nor the main
    /// thread. Compared with `NSWorkspace` and `lsappinfo` on macOS 26.
    pub fn GetFrontProcess(psn: *mut Psn) -> i16;
    pub fn GetProcessPID(psn: *const Psn, pid: *mut c_int) -> c_int;
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    pub fn IsSecureEventInputEnabled() -> u8;
}

unsafe extern "C" {
    #[link_name = "mach_task_self_"]
    pub static THIS_TASK: u32;
}
