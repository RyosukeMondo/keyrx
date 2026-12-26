//! Lets a trial break the program on purpose. Empty without the feature
//! `faults`, which a program for people never has.

/// Whether the trial asks for it now, by the variable `KEYRX_FAULT` (a list with
/// commas) and the file that `KEYRX_FAULT_WHEN` names, as soon as that exists.
#[must_use]
pub fn is_asked(what: &str) -> bool {
    #[cfg(feature = "faults")]
    {
        static ASKED: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
            let list = std::env::var("KEYRX_FAULT").unwrap_or_default();
            list.split(',').map(str::to_owned).collect()
        });
        let when = || std::env::var_os("KEYRX_FAULT_WHEN");
        ASKED.iter().any(|one| one == what)
            && when().is_none_or(|f| std::path::Path::new(&f).exists())
    }
    #[cfg(not(feature = "faults"))]
    {
        let _ = what;
        false
    }
}

/// Hangs or fails if the trial asked for it at this place: `hang-PLACE`,
/// `slow-PLACE` or `panic-PLACE`.
pub fn at(place: &'static str) {
    #[cfg(feature = "faults")]
    {
        let asked = |how: &str| is_asked(&format!("{how}-{place}"));
        while asked("hang") {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        if asked("slow") {
            // Longer than Windows waits in a trial that sets the limit lower,
            // shorter than the watchdog minds.
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
        if asked("panic") {
            #[allow(clippy::panic)]
            std::panic::panic_any("on purpose");
        }
    }
    let _ = place;
}
