//! From the old configuration to the new one.
//!
//! [`convert`] translates; [`check`] runs the old and the new engine side by
//! side on the same made-up typing and compares every key they send.
#![forbid(unsafe_code)]

pub mod ahead;
pub mod changed;
pub mod check;
mod convert;
mod keyboards;
pub mod known;
mod load;
pub mod random;
pub mod report;
pub mod speed;

pub use convert::{convert, Converted};
pub use load::load;
