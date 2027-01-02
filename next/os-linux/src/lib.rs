//! keyrx on Linux: evdev in, uinput out.
//!
//! The kernel does most of the safety work. A grab (`EVIOCGRAB`) belongs to an
//! open file, so it ends with the process, whatever ends that; and removing a
//! uinput device releases the keys it held.
#![deny(unsafe_code)]
#![cfg(target_os = "linux")]

mod claim;
mod clock;
mod dbus;
mod eye;
mod find;
mod handover;
mod input;
mod keys;
mod last_look;
mod linux;
mod node;
mod notice;
mod output;
mod prepare;
mod rights;
mod session;
mod stuck;
mod sync;

pub use eye::open as open_eye;
pub use find::{find, keyboards, Found};
pub use keys::{code_of, key_of};
pub use linux::Linux;
pub use notice::{show as show_notices, show_at as show_notices_at};
pub use output::{OUTPUT_NAME, OUTPUT_PREFIX};
pub use prepare::prepare;
pub use session::{watch as watch_session, watch_at as watch_session_at};
