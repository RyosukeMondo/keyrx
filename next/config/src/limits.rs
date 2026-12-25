//! How much a configuration may say, in any form: far more than a person
//! writes, and few enough that a hostile one is read in a moment.

/// Rules and blocks of conditions together.
pub const MOST_RULES: usize = 10_000;
/// Blocks for keyboards.
pub const MOST_KEYBOARDS: usize = 500;
/// Different layers.
pub const MOST_LAYERS: usize = 1_000;
/// Names in one condition of a settings file.
pub const MOST_NAMES: usize = 100;
/// Keys of one chord: more fingers than there are.
pub const MOST_KEYS: usize = 10;
