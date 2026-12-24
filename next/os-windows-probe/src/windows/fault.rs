//! Lets a trial break the program on purpose, or behave like the Windows that
//! Wine is not. Empty in the program for the PC.

/// Whether the trial asked for this; the variable holds a list with commas.
#[cfg(feature = "faults")]
pub fn asked(what: &str) -> bool {
    static ASKED: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
        let list = std::env::var("KEYRX_PROBE_FAULT").unwrap_or_default();
        list.split(',').map(str::to_owned).collect()
    });
    ASKED.iter().any(|a| a == what)
}

#[cfg(not(feature = "faults"))]
pub fn asked(_: &str) -> bool {
    false
}

/// Hangs or fails if the trial asked for it at this place.
pub fn at(place: &'static str) {
    #[cfg(feature = "faults")]
    {
        while asked(&format!("hang-{place}")) {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        if asked(&format!("panic-{place}")) {
            #[allow(clippy::panic)]
            std::panic::panic_any("on purpose");
        }
    }
    let _ = place;
}

/// What Windows does and Wine does not: the hook is not called while the
/// window in front belongs to the process that registered Raw Input.
pub fn hook_is_silent() -> bool {
    #[cfg(feature = "faults")]
    if asked("silent-hook") {
        use windows_sys::Win32::System::Threading::GetCurrentProcessId;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        let mut owner = 0;
        // SAFETY: only asks for numbers. Hook and Raw Input are in this process.
        return unsafe {
            GetWindowThreadProcessId(GetForegroundWindow(), &mut owner);
            owner == GetCurrentProcessId()
        };
    }
    false
}
