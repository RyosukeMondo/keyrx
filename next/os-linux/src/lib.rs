//! keyrx on Linux: evdev in, uinput out.
//!
//! The kernel does most of the safety work. A grab (`EVIOCGRAB`) belongs to an
//! open file, so it ends with the process, whatever ends that; and removing a
//! uinput device releases the keys it held.
#![deny(unsafe_code)]
#![cfg(target_os = "linux")]

mod clock;
mod dbus;
mod find;
mod input;
mod keys;
mod linux;
mod output;
mod prepare;
mod session;
mod sync;

pub use find::keyboards;
pub use keys::{code_of, key_of};
pub use linux::Linux;
pub use output::{OUTPUT_NAME, OUTPUT_PREFIX};
pub use prepare::prepare;
pub use session::{watch as watch_session, watch_at as watch_session_at};
