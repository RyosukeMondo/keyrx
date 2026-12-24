//! Lets a test break the program on purpose. Empty in the program for the PC.

/// Hangs or fails if the test asked for it at this place.
#[cfg(feature = "faults")]
pub fn at(place: &str) {
    let Ok(asked) = std::env::var("KEYRX_PROBE_FAULT") else {
        return;
    };
    if asked == format!("hang-{place}") {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    if asked == format!("panic-{place}") {
        #[allow(clippy::panic)]
        std::panic::panic_any("on purpose");
    }
}

#[cfg(not(feature = "faults"))]
pub fn at(_: &str) {}
