//! The one type of the control socket that [`crate::facts`] uses.

use serde::Serialize;

/// The place of a rule: like `RuleRef` in `next/host/src/protocol.rs`.
#[derive(Clone, Copy, Serialize)]
pub struct RuleRef {
    pub block: usize,
    pub rule: u32,
}
