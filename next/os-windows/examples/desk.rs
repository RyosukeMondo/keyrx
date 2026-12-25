//! What a program gets, for the trials in Wine and in the test VM. Never part
//! of keyrx: it writes down every key.
//!
//! ```text
//! desk FILE      a window that writes the keys it gets to FILE, one per line
//! desk --held    prints the keys that Windows believes to be down
//! desk --front   prints the class of the window in front
//! desk --send CODE...   sends scan codes, `-CODE` for a release, like any program
//! ```
#![allow(unsafe_code, clippy::unwrap_used, clippy::indexing_slicing)]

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

    use keyrx_os_windows::windows::{down, now, wide};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, SetFocus, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        KEYEVENTF_SCANCODE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClassNameW, GetForegroundWindow,
        GetMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow, MSG, WM_DESTROY,
        WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WNDCLASSW, WS_EX_TOPMOST,
        WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };

    static FILE: OnceLock<Mutex<File>> = OnceLock::new();

    pub fn main() {
        let words: Vec<String> = std::env::args().skip(1).collect();
        match words.first().map(String::as_str) {
            Some("--held") => {
                for place in down() {
                    let name = place.key().and_then(keyrx_engine::Key::name);
                    println!("{}", name.unwrap_or("?"));
                }
            }
            Some("--front") => println!("{}", front()),
            Some("--send") => words.iter().skip(1).for_each(|word| send(word)),
            Some(file) => window(file),
            None => eprintln!("desk FILE | --held | --front | --send CODE..."),
        }
    }

    fn front() -> String {
        let mut name = [0u16; 64];
        // SAFETY: `name` has the size that is told.
        let length = unsafe { GetClassNameW(GetForegroundWindow(), name.as_mut_ptr(), 64) };
        String::from_utf16_lossy(&name[..length.max(0) as usize])
    }

    fn send(word: &str) {
        let up = word.starts_with('-');
        let ki = KEYBDINPUT {
            wVk: 0,
            wScan: u16::from_str_radix(word.trim_start_matches('-'), 16).unwrap(),
            dwFlags: KEYEVENTF_SCANCODE | if up { KEYEVENTF_KEYUP } else { 0 },
            time: 0,
            dwExtraInfo: 0,
        };
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki },
        };
        // SAFETY: one structure, which lives until the call returns.
        let sent = unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
        println!("{sent}");
    }

    fn window(file: &str) {
        FILE.set(Mutex::new(File::create(file).unwrap())).unwrap();
        let name = wide("keyrx-desk");
        // SAFETY: a plain window of this thread; the texts live long enough.
        unsafe {
            let module = GetModuleHandleW(null());
            let mut class: WNDCLASSW = std::mem::zeroed();
            class.lpfnWndProc = Some(on_message);
            class.hInstance = module;
            class.lpszClassName = name.as_ptr();
            RegisterClassW(&class);
            let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
            let (left, top, width, height) = (60, 60, 500, 300);
            // Above all others, so that a click surely meets it.
            let window = CreateWindowExW(
                WS_EX_TOPMOST,
                name.as_ptr(),
                name.as_ptr(),
                style,
                left,
                top,
                width,
                height,
                null_mut(),
                null_mut(),
                module,
                null(),
            );
            SetForegroundWindow(window);
            SetFocus(window);
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        }
    }

    unsafe extern "system" fn on_message(
        window: HWND,
        message: u32,
        what: WPARAM,
        more: LPARAM,
    ) -> LRESULT {
        let word = match message {
            WM_KEYDOWN | WM_SYSKEYDOWN => "+",
            WM_KEYUP | WM_SYSKEYUP => "-",
            WM_DESTROY => {
                // SAFETY: a plain call.
                unsafe { PostQuitMessage(0) };
                ""
            }
            _ => "",
        };
        if !word.is_empty() {
            let scan = (more >> 16) & 0xFF;
            let extended = if more >> 24 & 1 == 1 { "e0" } else { "" };
            let mut file = FILE.get().unwrap().lock().unwrap();
            let now = now() / 1000;
            writeln!(file, "{word}{extended}{scan:02x} vk{what:02x} {now}").unwrap();
        }
        // SAFETY: hands on exactly what was received.
        unsafe { DefWindowProcW(window, message, what, more) }
    }
}
