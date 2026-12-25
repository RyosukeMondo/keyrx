//! Which keyboard a key comes from. This is the only place that knows.
//!
//! Windows does not say it to a hook. An extra driver can write a number
//! into `dwExtraInfo` (`docs/rebuild/24-windows-keyboards.md`); then a second
//! implementation reads it and lists the marked keyboards.

/// What a key event tells about its keyboard.
pub trait Marks: Send {
    /// The keyboard with this mark; `None`: it cannot be known. Never a guess.
    fn keyboard(&self, extra: usize) -> Option<u16>;

    /// Why rules for one keyboard are off, in words for the user.
    fn why_not(&self) -> Option<&'static str>;
}

/// There is no driver.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoDriver;

impl Marks for NoDriver {
    fn keyboard(&self, _: usize) -> Option<u16> {
        None
    }

    fn why_not(&self) -> Option<&'static str> {
        Some(
            "Windows does not say which keyboard a key is from; rules for single keyboards need \
             an extra driver, everything else works",
        )
    }
}
