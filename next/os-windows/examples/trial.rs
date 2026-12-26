//! What a trial has to know or to break, in Wine and in the test VM. Never
//! part of keyrx: it writes down keys.
//!
//! ```text
//! trial --watch FILE        keeps one line in FILE: when, locked, desktop, active (this
//!                           session has the screen), trust and class of the window in
//!                           front, numlock, and which Ctrl, Shift, Alt and Win are down.
//!                           Never another key: it runs while a password is typed
//! trial --sign-in-screen    yes or no
//! trial --raw FILE          every key as a hook gets it: scan, vk, flags, `dwExtraInfo`
//! trial --both FILE [eat]   the same, and beside it (`raw`) every key as Raw Input gets it;
//!                           with `eat` the hook stops every key; with `arm MODIFIER` it
//!                           also sends, after each real press of a key that has no release
//!                           on a Japanese layout, that key once more with the modifier (a
//!                           scan code), and stops these, too: does the release come then?
//! trial --slow-hook MS      a hook that takes so long for every key; a line for each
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
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use keyrx_os_windows::keys::Place;
    use keyrx_os_windows::windows::look::{desktop_is_there, is_locked, trust_in_front};
    use keyrx_os_windows::windows::user::trust;
    use keyrx_os_windows::windows::{down, wide, Handle};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe,
    };
    use windows_sys::Win32::System::RemoteDesktop::{
        ProcessIdToSessionId, WTSGetActiveConsoleSessionId,
    };
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
    use windows_sys::Win32::UI::Accessibility::{FILTERKEYS, STICKYKEYS};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        KEYEVENTF_SCANCODE, VK_NUMLOCK,
    };
    use windows_sys::Win32::UI::Input::{
        GetRawInputData, RegisterRawInputDevices, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
        RIDEV_INPUTSINK, RID_INPUT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClassNameW,
        GetForegroundWindow, GetMessageTime, GetMessageW, PostThreadMessageW, RegisterClassW,
        SetWindowsHookExW, SystemParametersInfoW, HWND_MESSAGE, KBDLLHOOKSTRUCT, MSG,
        SPI_GETFILTERKEYS, SPI_GETSTICKYKEYS, SPI_SETFILTERKEYS, SPI_SETSTICKYKEYS, WH_KEYBOARD_LL,
        WM_APP, WM_INPUT, WNDCLASSW,
    };

    const CHANGE_OTHERS: [&str; 8] = [
        "LCtrl", "RCtrl", "LShift", "RShift", "LAlt", "RAlt", "LMeta", "RMeta",
    ];
    static FILE: OnceLock<Mutex<File>> = OnceLock::new();
    static SLOW: OnceLock<Duration> = OnceLock::new();
    static EATS: OnceLock<bool> = OnceLock::new();
    static ARMS: OnceLock<u16> = OnceLock::new();
    const OURS: usize = 0x4B59_0003;

    pub fn main() {
        let words: Vec<String> = std::env::args().skip(1).collect();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        match words[..] {
            ["--watch", file] => watch(file),
            ["--sign-in-screen"] => println!("{}", if sign_in_screen() { "yes" } else { "no" }),
            ["--raw", file] => {
                FILE.set(Mutex::new(File::create(file).unwrap())).unwrap();
                hook();
            }
            ["--both", file, ref how @ ..] => {
                FILE.set(Mutex::new(File::create(file).unwrap())).unwrap();
                EATS.set(!how.is_empty()).unwrap();
                if let ["arm", modifier] = how {
                    ARMS.set(u16::from_str_radix(modifier, 16).unwrap())
                        .unwrap();
                }
                raw_input();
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

    /// The file holds the state of now, and when that was. A new thread each
    /// time: Windows keeps `NumLock` of an old one that reads no messages.
    fn watch(file: &str) {
        let new = format!("{file}.new");
        loop {
            let state = std::thread::spawn(state).join().unwrap();
            let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
            let line = format!("at={} {state}\n", at.as_millis());
            // Whoever reads it at this moment may be in the way; soon again.
            let _ = std::fs::write(&new, line).and_then(|()| std::fs::rename(&new, file));
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// `yes` if the screen shows where one signs in or unlocks: the program of
    /// Windows for that runs in the session that has the screen.
    fn sign_in_screen() -> bool {
        // SAFETY: the structure says its size; the handle is closed by `Handle`.
        unsafe {
            let screen = WTSGetActiveConsoleSessionId();
            let all = Handle::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)).unwrap();
            let mut one: PROCESSENTRY32W = std::mem::zeroed();
            one.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(all.raw(), &mut one);
            while more != 0 {
                let name = one.szExeFile.split(|c| *c == 0).next().unwrap();
                let mut session = u32::MAX;
                if String::from_utf16_lossy(name).eq_ignore_ascii_case("LogonUI.exe")
                    && ProcessIdToSessionId(one.th32ProcessID, &mut session) != 0
                    && session == screen
                {
                    return true;
                }
                more = Process32NextW(all.raw(), &mut one);
            }
        }
        false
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
        let name = |place: &Place| place.key().and_then(keyrx_engine::Key::name);
        let mut held: Vec<_> = down().iter().filter_map(name).collect();
        held.retain(|name| CHANGE_OTHERS.contains(name));
        held.sort_unstable();
        let held = held.join("+");
        format!(
            "locked={locked} desktop={desktop} active={active} trust={trust:x} numlock={numlock} held={held} front={front}"
        )
    }

    fn arm(scan: u16, modifier: u16) {
        let one = |scan, up| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: scan,
                    dwFlags: KEYEVENTF_SCANCODE | if up { KEYEVENTF_KEYUP } else { 0 },
                    time: 0,
                    dwExtraInfo: OURS,
                },
            },
        };
        let all = [one(modifier, false), one(scan, false), one(modifier, true)];
        // SAFETY: three structures of the size that is told.
        unsafe { SendInput(3, all.as_ptr(), size_of::<INPUT>() as i32) };
    }

    fn messages() {
        // SAFETY: the plain message loop of this thread.
        unsafe {
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                if let (WM_APP, Some(modifier)) = (message.message, ARMS.get()) {
                    arm(message.wParam as u16, *modifier);
                }
                DispatchMessageW(&message);
            }
        }
    }

    /// To a window that nobody sees, whoever has the front.
    fn raw_input() {
        let name = wide("keyrx-trial-raw");
        // SAFETY: the structures and texts live until the calls return.
        unsafe {
            let mut class: WNDCLASSW = std::mem::zeroed();
            class.lpfnWndProc = Some(on_raw);
            class.hInstance = GetModuleHandleW(null());
            class.lpszClassName = name.as_ptr();
            RegisterClassW(&class);
            let (text, none) = (name.as_ptr(), null_mut());
            let only_messages = HWND_MESSAGE;
            let window = CreateWindowExW(
                0,
                text,
                text,
                0,
                0,
                0,
                0,
                0,
                only_messages,
                none,
                class.hInstance,
                null(),
            );
            let keyboards = RAWINPUTDEVICE {
                usUsagePage: 1,
                usUsage: 6,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: window,
            };
            let size = size_of::<RAWINPUTDEVICE>() as u32;
            assert!(RegisterRawInputDevices(&keyboards, 1, size) != 0);
        }
    }

    unsafe extern "system" fn on_raw(window: HWND, message: u32, a: WPARAM, b: LPARAM) -> LRESULT {
        if message == WM_INPUT {
            // SAFETY: the buffer is as large as said, and holds a keyboard's
            // message, because only those were asked for.
            let key = unsafe {
                let mut raw: RAWINPUT = std::mem::zeroed();
                let mut size = size_of::<RAWINPUT>() as u32;
                let head = size_of::<RAWINPUTHEADER>() as u32;
                GetRawInputData(b as _, RID_INPUT, (&raw mut raw).cast(), &mut size, head);
                raw.data.keyboard
            };
            let up = if key.Flags & 1 == 0 { '+' } else { '-' };
            let (scan, vk, flags) = (key.MakeCode, key.VKey, key.Flags);
            let mut file = FILE.get().unwrap().lock().unwrap();
            // SAFETY: only asks for a number.
            let then = unsafe { GetMessageTime() } as u32;
            let late = late(then);
            writeln!(
                file,
                "raw {up} scan{scan:x} vk{vk:02x} flags{flags:02x}{late}"
            )
            .unwrap();
        }
        // SAFETY: hands on exactly what was received.
        unsafe { DefWindowProcW(window, message, a, b) }
    }

    /// With `KEYRX_LATE` set: when Windows says that it was, and how long ago.
    fn late(then: u32) -> String {
        if std::env::var_os("KEYRX_LATE").is_none() {
            return String::new();
        }
        // SAFETY: only asks for a number.
        let now = unsafe { GetTickCount() };
        format!(" at{then} late{}", now.wrapping_sub(then) as i32)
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
                let from = match key.dwExtraInfo {
                    0 => String::new(),
                    extra => format!(" extra{extra:x}"),
                };
                let late = late(key.time);
                writeln!(
                    file.lock().unwrap(),
                    "{up} scan{scan:x} vk{vk:02x} flags{flags:02x}{from}{late}"
                )
                .unwrap();
            }
            let japanese = (0xF0..=0xFD).contains(&key.vkCode) || key.vkCode == 0x19;
            if ARMS.get().is_some() && japanese && key.flags & 0x90 == 0 {
                // SAFETY: a message to this thread, which reads them.
                unsafe {
                    PostThreadMessageW(GetCurrentThreadId(), WM_APP, key.scanCode as usize, 0)
                };
            }
            if let Some(time) = SLOW.get() {
                println!("slow");
                std::thread::sleep(*time);
            }
        }
        if code == 0 && EATS.get() == Some(&true) {
            return 1;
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
                DisconnectNamedPipe(pipe.raw());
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
