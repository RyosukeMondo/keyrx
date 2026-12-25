//! What a trial has to know or to break, in Wine and in the test VM. Never
//! part of keyrx: it writes down keys.
//!
//! ```text
//! trial --watch FILE        one line whenever it changes: locked, desktop, active (this
//!                           session has the screen), trust and class of the window in
//!                           front, numlock, keys that are down
//! trial --raw FILE          every key as a hook gets it: scan, vk, flags
//! trial --slow-hook MS      a hook that takes so long for every key
//! trial --window CLASS      a hidden window of this class
//! trial --pipe NAME         takes the name of a pipe, with the trust it has
//! trial --access WHAT       sticky, filter or off; prints what Windows says then
//! ```
#![allow(unsafe_code, clippy::unwrap_used)]

#[cfg(windows)]
fn main() {
    windows::main();
}

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
mod windows {
    use std::fs::File;
    use std::io::Write;
    use std::ptr::{null, null_mut};
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

    use keyrx_os_windows::keys::Place;
    use keyrx_os_windows::windows::look::{desktop_is_there, is_locked, trust_in_front};
    use keyrx_os_windows::windows::user::trust;
    use keyrx_os_windows::windows::{down, wide, Handle};
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW};
    use windows_sys::Win32::System::RemoteDesktop::{
        ProcessIdToSessionId, WTSGetActiveConsoleSessionId,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::Accessibility::{FILTERKEYS, STICKYKEYS};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_NUMLOCK};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClassNameW,
        GetForegroundWindow, GetMessageW, RegisterClassW, SetWindowsHookExW, SystemParametersInfoW,
        KBDLLHOOKSTRUCT, MSG, SPI_GETFILTERKEYS, SPI_GETSTICKYKEYS, SPI_SETFILTERKEYS,
        SPI_SETSTICKYKEYS, WH_KEYBOARD_LL, WNDCLASSW,
    };

    static FILE: OnceLock<Mutex<File>> = OnceLock::new();
    static SLOW: OnceLock<Duration> = OnceLock::new();

    pub fn main() {
        let words: Vec<String> = std::env::args().skip(1).collect();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        match words[..] {
            ["--watch", file] => watch(file),
            ["--raw", file] => {
                FILE.set(Mutex::new(File::create(file).unwrap())).unwrap();
                hook();
            }
            ["--slow-hook", ms] => {
                let time = Duration::from_millis(ms.parse().unwrap());
                SLOW.set(time).unwrap();
                hook();
            }
            ["--window", class] => window(class),
            ["--pipe", name] => pipe(name),
            ["--access", what] => access(what),
            _ => eprintln!("see the top of examples/trial.rs"),
        }
    }

    fn watch(file: &str) {
        let mut file = File::create(file).unwrap();
        let mut before = String::new();
        loop {
            let now = state();
            if now != before {
                writeln!(file, "{now}").unwrap();
                before = now;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn state() -> String {
        let locked = match is_locked() {
            Some(true) => "yes",
            Some(false) => "no",
            None => "unknown",
        };
        let mut class = [0u16; 128];
        // SAFETY: the buffer is as large as said.
        let (length, numlock) = unsafe {
            let window = GetForegroundWindow();
            let length = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
            (length, GetKeyState(i32::from(VK_NUMLOCK)) & 1)
        };
        let front =
            String::from_utf16_lossy(class.get(..usize::try_from(length).unwrap()).unwrap());
        let (mut session, desktop) = (0, desktop_is_there());
        // SAFETY: only asks for numbers.
        let active = unsafe {
            ProcessIdToSessionId(GetCurrentProcessId(), &mut session);
            WTSGetActiveConsoleSessionId() == session
        };
        let trust = trust_in_front().and_then(Result::ok).unwrap_or(0);
        let name = |place: &Place| place.key().and_then(keyrx_engine::Key::name).unwrap_or("?");
        let mut held: Vec<_> = down().iter().map(name).collect();
        held.sort_unstable();
        let held = held.join("+");
        format!(
            "locked={locked} desktop={desktop} active={active} trust={trust:x} numlock={numlock} held={held} front={front}"
        )
    }

    fn messages() {
        // SAFETY: the plain message loop of this thread.
        unsafe {
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        }
    }

    fn hook() {
        // SAFETY: the function stays loaded as long as the process.
        let hook =
            unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), GetModuleHandleW(null()), 0) };
        assert!(!hook.is_null());
        println!("ready");
        messages();
    }

    unsafe extern "system" fn on_key(code: i32, message: WPARAM, info: LPARAM) -> LRESULT {
        if code == 0 {
            // SAFETY: Windows passes a pointer to this structure then.
            let key = unsafe { &*(info as *const KBDLLHOOKSTRUCT) };
            if let Some(file) = FILE.get() {
                let up = if key.flags & 0x80 == 0 { '+' } else { '-' };
                let (scan, vk, flags) = (key.scanCode, key.vkCode, key.flags);
                writeln!(
                    file.lock().unwrap(),
                    "{up} scan{scan:x} vk{vk:02x} flags{flags:02x}"
                )
                .unwrap();
            }
            if let Some(time) = SLOW.get() {
                std::thread::sleep(*time);
            }
        }
        // SAFETY: hands on exactly what was received.
        unsafe { CallNextHookEx(null_mut(), code, message, info) }
    }

    fn window(class: &str) {
        let name = wide(class);
        // SAFETY: the structure and texts live until the calls return.
        unsafe {
            let mut class: WNDCLASSW = std::mem::zeroed();
            class.lpfnWndProc = Some(DefWindowProcW);
            class.hInstance = GetModuleHandleW(null());
            class.lpszClassName = name.as_ptr();
            RegisterClassW(&class);
            let (text, module) = (name.as_ptr(), class.hInstance);
            let none = null_mut();
            let window = CreateWindowExW(
                0,
                text,
                text,
                0,
                0,
                0,
                0,
                0,
                none,
                null_mut(),
                module,
                null(),
            );
            assert!(!window.is_null());
        }
        println!("ready");
        messages();
    }

    fn pipe(name: &str) {
        let name = wide(name);
        // SAFETY: the name ends with zero and lives until the calls return.
        unsafe {
            let made =
                CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX, 0, 1, 512, 512, 0, null());
            let pipe = Handle::new(made).unwrap();
            println!("ready, trust {:#x}", trust(&pipe).unwrap());
            loop {
                ConnectNamedPipe(pipe.raw(), null_mut());
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }

    /// Bit 0 means "on" in both structures.
    fn access(what: &str) {
        const ON: u32 = 1;
        let mut sticky = STICKYKEYS {
            cbSize: size_of::<STICKYKEYS>() as u32,
            dwFlags: 0,
        };
        // SAFETY: all numbers in it may be zero.
        let mut filter: FILTERKEYS = unsafe { std::mem::zeroed() };
        filter.cbSize = size_of::<FILTERKEYS>() as u32;
        let ask = |action, size, data| {
            // SAFETY: the structures are as large as they say.
            assert!(unsafe { SystemParametersInfoW(action, size, data, 0) } != 0);
        };
        let (a, b) = (sticky.cbSize, filter.cbSize);
        ask(SPI_GETSTICKYKEYS, a, (&raw mut sticky).cast());
        ask(SPI_GETFILTERKEYS, b, (&raw mut filter).cast());
        let set = |flags: u32, on| if on { flags | ON } else { flags & !ON };
        sticky.dwFlags = set(sticky.dwFlags, what == "sticky");
        filter.dwFlags = set(filter.dwFlags, what == "filter");
        ask(SPI_SETSTICKYKEYS, a, (&raw mut sticky).cast());
        ask(SPI_SETFILTERKEYS, b, (&raw mut filter).cast());
        ask(SPI_GETSTICKYKEYS, a, (&raw mut sticky).cast());
        ask(SPI_GETFILTERKEYS, b, (&raw mut filter).cast());
        println!(
            "sticky={} filter={}",
            sticky.dwFlags & ON,
            filter.dwFlags & ON
        );
    }
}
