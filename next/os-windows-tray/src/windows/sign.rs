//! The sign itself: a hidden window, the picture in the notification area and
//! its menu.

use std::io::{Error, Result};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};

use keyrx_os_windows::windows::look::is_raised;
use keyrx_os_windows::windows::{why, wide, Handle};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_NONE, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, ChangeWindowMessageFilterEx, CreateIconIndirect, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyIcon, DestroyMenu, DispatchMessageW, EndMenu, FindWindowW, GetMessageW,
    GetSystemMetrics, GetWindowThreadProcessId, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SetForegroundWindow, SetTimer, TrackPopupMenuEx, HICON, ICONINFO,
    MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, MSGFLT_ALLOW, SM_CXSMICON, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CONTEXTMENU, WM_ENDSESSION, WM_NULL,
    WM_QUERYENDSESSION, WM_TIMER, WM_USER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};

use super::{is_at_sign_in, yamy, App, APP};
use crate::picture::{draw, Look};
use crate::words::Entry;

const CLASS: &str = "keyrx-tray";
const NUMBER: u32 = 1;
/// The notification area tells of the mouse with it.
const POINTED: u32 = WM_APP + 1;
const UPDATE: u32 = WM_APP + 2;
const GO: u32 = WM_APP + 3;
/// A click, and Enter or Space.
const CLICKED: u32 = WM_USER;
const KEYED: u32 = WM_USER + 1;
/// Adding the picture fails while the desktop is still starting.
const TIMER: usize = 1;
const ADD_AGAIN_MS: u32 = 1000;

static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// Messages between copies of this program, and that of a new desktop.
static QUIT: AtomicU32 = AtomicU32::new(0);
static SHOW: AtomicU32 = AtomicU32::new(0);
static NEW_DESKTOP: AtomicU32 = AtomicU32::new(0);

fn register(name: &str) -> u32 {
    let name = wide(name);
    // SAFETY: the text ends with zero and lives until the call returns.
    unsafe { RegisterWindowMessageW(name.as_ptr()) }
}

fn post(message: u32) {
    let window = WINDOW.load(Ordering::Acquire) as HWND;
    if !window.is_null() {
        // SAFETY: a message without pointers.
        unsafe { PostMessageW(window, message, 0, 0) };
    }
}

pub fn update(_: &App) {
    post(UPDATE);
}

/// The sign goes away and this program ends.
pub fn go() {
    post(GO);
}

fn running() -> Option<HWND> {
    let class = wide(CLASS);
    // SAFETY: the text ends with zero and lives until the call returns.
    let window = unsafe { FindWindowW(class.as_ptr(), null()) };
    (!window.is_null()).then_some(window)
}

/// Shows the menu's first line of the sign that is there. `false`: there is none.
pub fn show_running() -> bool {
    let Some(window) = running() else {
        return false;
    };
    // SAFETY: a message without pointers.
    unsafe { PostMessageW(window, register("keyrx-tray-show"), 0, 0) };
    true
}

/// Waits some seconds until no sign is there. Whether that is so.
pub fn wait_for_running() -> bool {
    const PATIENCE_MS: u32 = 10_000;
    let Some(window) = running() else {
        return true;
    };
    // SAFETY: only asks for a number; the handle is closed by `Handle`.
    unsafe {
        let mut process = 0;
        GetWindowThreadProcessId(window, &mut process);
        let process = Handle::new(OpenProcess(SYNCHRONIZE, 0, process));
        match process {
            Ok(process) => WaitForSingleObject(process.raw(), PATIENCE_MS) == WAIT_OBJECT_0,
            // It has more rights, or is gone.
            Err(_) => {
                let tries = PATIENCE_MS / 100;
                (0..tries).any(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    running().is_none()
                })
            }
        }
    }
}

/// Ends the sign that is there, and with it the service. Whether it is gone.
pub fn end_running() -> bool {
    if let Some(window) = running() {
        // SAFETY: a message without pointers.
        unsafe { PostMessageW(window, register("keyrx-tray-quit"), 0, 0) };
    }
    wait_for_running()
}

fn icon(look: Look) -> HICON {
    // SAFETY: the bitmaps are as large as said, copied into the icon and given
    // back.
    unsafe {
        let size = GetSystemMetrics(SM_CXSMICON).clamp(16, 64);
        let points = draw(look, u16::try_from(size).unwrap_or(16));
        let colour = CreateBitmap(size, size, 1, 32, points.as_ptr().cast());
        let nothing = vec![0u8; 64 * 64 / 8];
        let mask = CreateBitmap(size, size, 1, 1, nothing.as_ptr().cast());
        let what = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: colour,
        };
        let icon = CreateIconIndirect(&what);
        DeleteObject(colour);
        DeleteObject(mask);
        icon
    }
}

/// Copies `text` into a field of Windows, cut where it is too long.
fn put(field: &mut [u16], text: &str) {
    let room = field.len().saturating_sub(1);
    let mut length = 0;
    for letter in text.chars() {
        let mut units = [0; 2];
        let units = letter.encode_utf16(&mut units);
        if length + units.len() > room {
            break;
        }
        if let Some(place) = field.get_mut(length..length + units.len()) {
            place.copy_from_slice(units);
        }
        length += units.len();
    }
    if let Some(end) = field.get_mut(length) {
        *end = 0;
    }
}

fn data(window: HWND) -> NOTIFYICONDATAW {
    // SAFETY: zeros are allowed in every field.
    let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = window;
    data.uID = NUMBER;
    data
}

/// Shows what is so now; adds the picture if it is not there.
fn refresh(app: &App, window: HWND) {
    let view = app.view();
    let mut data = data(window);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    data.uCallbackMessage = POINTED;
    data.hIcon = icon(view.look);
    put(&mut data.szTip, &view.text);
    // SAFETY: the structure says its size; Windows copies the icon.
    unsafe {
        if Shell_NotifyIconW(NIM_MODIFY, &data) == 0 {
            if Shell_NotifyIconW(NIM_ADD, &data) == 0 {
                SetTimer(window, TIMER, ADD_AGAIN_MS, None);
            } else {
                data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                Shell_NotifyIconW(NIM_SETVERSION, &data);
            }
        }
        DestroyIcon(data.hIcon);
    }
}

/// A short notice beside the sign.
pub fn tell(app: &App, text: &str) {
    let window = WINDOW.load(Ordering::Acquire) as HWND;
    let mut data = data(window);
    let view = app.view();
    // The notice shows the picture of the sign, which may still be the old one.
    data.uFlags = NIF_INFO | NIF_ICON;
    data.hIcon = icon(view.look);
    data.dwInfoFlags = NIIF_NONE;
    put(&mut data.szInfoTitle, &view.text);
    put(&mut data.szInfo, text);
    // SAFETY: the structure says its size; Windows copies the icon.
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &data);
        DestroyIcon(data.hIcon);
    }
}

/// The entries that make sense now, each with a hook before it or not; `None`
/// is a line between them.
fn entries(app: &App) -> Vec<Option<(Entry, bool)>> {
    let plain = |entry| Some((entry, false));
    let current = app.view();
    let mut all = Vec::new();
    let priority = matches!(current.first, Some(Entry::EndYamy))
        || (current.look == crate::picture::Look::Trouble && current.first == Some(Entry::Resume));
    if priority {
        all.extend(current.first.map(plain));
    }
    let toggle = if priority { None } else { current.first };
    all.extend(crate::words::primary(toggle).into_iter().map(plain));
    all.extend([
        None,
        plain(Entry::Reload(
            super::lock(&app.status).as_ref().and_then(|s| s.recovery),
        )),
        plain(Entry::OpenSettings),
        None,
    ]);
    all.push(Some((Entry::AtSignIn, is_at_sign_in())));
    all.push(Some((Entry::Raised, is_raised())));
    all.push(None);
    if yamy::can_come_back() {
        all.push(plain(Entry::BackToYamy));
    }
    all.push(plain(Entry::Quit));
    all
}

fn menu(app: &'static App, window: HWND, (x, y): (i32, i32)) {
    let all = entries(app);
    // SAFETY: the texts end with zero and live until the calls return; the menu
    // is given back.
    let chosen = unsafe {
        let menu = CreatePopupMenu();
        let title = wide(&app.view().text);
        AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, title.as_ptr());
        for (number, entry) in (1..).zip(&all) {
            if let Some((entry, checked)) = entry {
                let text = wide(app.words.entry(*entry));
                let how = MF_STRING | if *checked { MF_CHECKED } else { 0 };
                AppendMenuW(menu, how, number, text.as_ptr());
            } else {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
        }
        // Without these two it stays open when the user clicks elsewhere.
        SetForegroundWindow(window);
        let how = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenuEx(menu, how, x, y, window, null());
        PostMessageW(window, WM_NULL, 0, 0);
        DestroyMenu(menu);
        chosen
    };
    let place = usize::try_from(chosen).ok().and_then(|n| n.checked_sub(1));
    if let Some(Some((entry, _))) = place.and_then(|place| all.get(place).copied()) {
        std::thread::spawn(move || app.choose(entry));
    }
}

/// Stays until the user quits or signs out. `ready` is called when notices can
/// be shown.
///
/// # Errors
///
/// When Windows gives no window.
pub fn stay(app: &'static App, ready: impl FnOnce()) -> Result<()> {
    QUIT.store(register("keyrx-tray-quit"), Ordering::Release);
    SHOW.store(register("keyrx-tray-show"), Ordering::Release);
    NEW_DESKTOP.store(register("TaskbarCreated"), Ordering::Release);
    let name = wide(CLASS);
    // SAFETY: the structures and texts live until the calls return, and the loop
    // is that of the thread that made the window.
    unsafe {
        let module = GetModuleHandleW(null());
        let mut class: WNDCLASSW = std::mem::zeroed();
        class.lpfnWndProc = Some(on_message);
        class.hInstance = module;
        class.lpszClassName = name.as_ptr();
        RegisterClassW(&class);
        let (place, none) = (name.as_ptr(), null_mut());
        let how = WS_EX_TOOLWINDOW;
        let window = CreateWindowExW(
            how,
            place,
            place,
            WS_POPUP,
            0,
            0,
            0,
            0,
            none,
            null_mut(),
            module,
            null(),
        );
        if window.is_null() {
            return Err(why());
        }
        // The desktop and the installer have fewer rights than a raised copy.
        for message in [&QUIT, &SHOW, &NEW_DESKTOP] {
            let message = message.load(Ordering::Acquire);
            ChangeWindowMessageFilterEx(window, message, MSGFLT_ALLOW, null_mut());
        }
        WINDOW.store(window as isize, Ordering::Release);
        refresh(app, window);
        ready();
        let mut message: MSG = std::mem::zeroed();
        loop {
            match GetMessageW(&mut message, null_mut(), 0, 0) {
                0 => break,
                -1 => return Err(Error::last_os_error()),
                _ => DispatchMessageW(&message),
            };
        }
        Shell_NotifyIconW(NIM_DELETE, &data(window));
    }
    Ok(())
}

/// Two signed numbers of 16 bits in one.
fn point(both: usize) -> (i32, i32) {
    let half = |bits: usize| i32::from((bits & 0xFFFF) as u16 as i16);
    (half(both), half(both >> 16))
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    what: WPARAM,
    more: LPARAM,
) -> LRESULT {
    let Some(app) = APP.get() else {
        // SAFETY: hands on exactly what was received.
        return unsafe { DefWindowProcW(window, message, what, more) };
    };
    let is = |known: &AtomicU32| message == known.load(Ordering::Acquire);
    match message {
        POINTED => {
            let event = (more as usize & 0xFFFF) as u32;
            if [WM_CONTEXTMENU, CLICKED, KEYED].contains(&event) {
                menu(app, window, point(what));
            }
        }
        UPDATE => refresh(app, window),
        WM_TIMER => {
            // SAFETY: a timer of this window.
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::KillTimer(window, what) };
            refresh(app, window);
        }
        // SAFETY: ends the loop of this thread.
        GO => unsafe { PostQuitMessage(0) },
        // The service hears of it itself. It must not be started again.
        WM_QUERYENDSESSION => {
            app.leaving.store(true, Ordering::Release);
            return 1;
        }
        WM_ENDSESSION if what == 0 => app.leaving.store(false, Ordering::Release),
        _ if is(&NEW_DESKTOP) => refresh(app, window),
        _ if is(&SHOW) => tell(app, app.words.runs()),
        _ if is(&QUIT) => {
            // A normal installer cannot dismiss an administrator's menu.
            // Leave its inner message loop before the service posts GO.
            // SAFETY: ends only a menu of this thread, if one is open.
            unsafe { EndMenu() };
            std::thread::spawn(|| app.choose(Entry::Quit));
        }
        // SAFETY: hands on exactly what was received.
        _ => return unsafe { DefWindowProcW(window, message, what, more) },
    }
    0
}
