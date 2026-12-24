//! The window: shows the page of the guide, starts and ends the measurement.
//! It works with the mouse alone and lets no key message through, so typing
//! can neither press a button nor leave a letter anywhere.

use std::cell::RefCell;
use std::ptr::null_mut;
use std::rc::Rc;
use std::sync::atomic::Ordering;

use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows_sys::Win32::UI::Input::Ime::ImmAssociateContext;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, LoadCursorW,
    PostQuitMessage, RegisterClassW, SetTimer, ShowWindow, BS_OWNERDRAW, IDC_ARROW, MSG,
    PBT_APMSUSPEND, SW_HIDE, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_DRAWITEM, WM_ENDSESSION,
    WM_ERASEBKGND, WM_KEYFIRST, WM_KEYLAST, WM_PAINT, WM_POWERBROADCAST, WM_TIMER, WNDCLASSW,
    WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_VISIBLE,
};

use super::paint::{self, Style};
use super::thread::Looping;
use super::{fault, guard, hook, raw, wide, SHARED};
use crate::guide::{Guide, Page, Screen};
use crate::{file, result};

const NEXT: usize = 1;
const STOP: usize = 2;
const TICK_MS: u32 = 100;

struct Ui {
    guide: Guide,
    screen: Rc<Screen>,
    style: Rc<Style>,
    threads: Vec<Looping>,
    /// What to say at the end.
    result: String,
    next: HWND,
    stop: HWND,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

/// `None` while the window is already busy: Windows may call from within.
fn with<T>(f: impl FnOnce(&mut Ui) -> T) -> Option<T> {
    UI.with(|ui| ui.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Shows the window until it is closed.
///
/// # Errors
/// If Windows gives no window.
pub fn show() -> Result<(), String> {
    let window = open()?;
    SHARED.window.store(window as isize, Ordering::Release);
    guard::WINDOW.alive();
    // SAFETY: calls about the window of this thread, then its message loop.
    unsafe {
        if SetTimer(window, 1, TICK_MS, None) == 0 {
            return Err(format!(
                "Windowsが時計をくれませんでした(番号 {})。",
                GetLastError()
            ));
        }
        ShowWindow(window, SW_SHOW);
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if (WM_KEYFIRST..=WM_KEYLAST).contains(&message.message) {
                message = std::mem::zeroed();
                continue;
            }
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

fn open() -> Result<HWND, String> {
    let (class, title) = (wide("keyrx-probe"), wide("キーボードの測定"));
    let style = Style::new();
    let look = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    let (width, height) = style.window_size(look);
    // SAFETY: the texts live until the calls return; `on_message` has the
    // signature Windows asks for.
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        let mut kind: WNDCLASSW = std::mem::zeroed();
        kind.lpfnWndProc = Some(on_message);
        kind.hInstance = module;
        kind.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        kind.lpszClassName = class.as_ptr();
        RegisterClassW(&kind);
        let (x, y) = paint::middle(width, height);
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            look,
            x,
            y,
            width,
            height,
            null_mut(),
            null_mut(),
            module,
            std::ptr::null(),
        );
        if window.is_null() {
            return Err(format!("窓を開けませんでした(番号 {})。", GetLastError()));
        }
        // No input method: it could show or remember what is typed.
        ImmAssociateContext(window, null_mut());
        let button = |id: usize| {
            let [x, y, w, h] = style.button(id == STOP);
            let class = wide("BUTTON");
            let look = WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32;
            let (id, none) = (id as *mut _, std::ptr::null());
            let button = CreateWindowExW(
                0,
                class.as_ptr(),
                none,
                look,
                x,
                y,
                w,
                h,
                window,
                id,
                module,
                none.cast(),
            );
            // A pressed button gets the keys, so no input method there either.
            ImmAssociateContext(button, null_mut());
            button
        };
        let (next, stop) = (button(NEXT), button(STOP));
        if stop.is_null() {
            return Err("「止める」ボタンを作れないので、測定しません。".to_owned());
        }
        let guide = Guide::default();
        let screen = Rc::new(guide.screen(0, 0, ""));
        let ui = Ui {
            guide,
            screen,
            style: Rc::new(style),
            threads: Vec::new(),
            result: String::new(),
            next,
            stop,
        };
        UI.with(|place| *place.borrow_mut() = Some(ui));
        Ok(window)
    }
}

impl Ui {
    /// Brings everything in line with the time and the page of the guide.
    fn go_on(&mut self) {
        if SHARED.way_out.load(Ordering::Acquire) {
            self.guide.stop();
        }
        let now = SHARED.now();
        let strokes = self.strokes();
        self.guide.tick(now, strokes);
        if self.guide.measures() && self.threads.is_empty() {
            self.start();
        }
        let step = self.guide.step();
        SHARED
            .step
            .store(step.map_or(0, |s| s + 1), Ordering::Release);
        if step.is_some() {
            fault::at("window");
        }
        if !self.guide.measures() && !self.threads.is_empty() {
            self.end();
            if self.guide.page() == Page::Done {
                self.result = finish();
            }
        }
        self.screen = Rc::new(self.guide.screen(now, self.strokes(), &self.result));
    }

    fn strokes(&self) -> u32 {
        let mut record = SHARED.record();
        record.forget(SHARED.now());
        let step = self.guide.step();
        step.and_then(|s| record.tallies.get(s))
            .map_or(0, |t| t.strokes + t.not_held)
    }

    fn start(&mut self) {
        for start in [raw::start, hook::start] {
            match start() {
                Ok(thread) => self.threads.push(thread),
                Err(why) => {
                    self.end();
                    self.result = why;
                    self.guide.fail();
                    return;
                }
            }
        }
    }

    /// The hook goes first; when this returns nothing looks at keys any more.
    fn end(&mut self) {
        SHARED.step.store(0, Ordering::Release);
        while let Some(thread) = self.threads.pop() {
            thread.end();
        }
        SHARED.way_out.store(false, Ordering::Release);
    }
}

/// Writes the file next to the program and says what came out.
fn finish() -> String {
    let record = SHARED.record();
    let verdict = result::verdict(&record).sentence();
    let program = std::env::current_exe().ok();
    let saved = program
        .as_deref()
        .and_then(std::path::Path::parent)
        .and_then(|dir| file::save(dir, &result::text(&record)).ok());
    match saved {
        Some(path) => format!(
            "{verdict}\n\n結果のファイル(メモ帳で読めます。回数だけが入っています):\n{}",
            path.display()
        ),
        None => format!(
            "{verdict}\n\n結果のファイルは書けませんでした。この画面を写真に撮ってください。"
        ),
    }
}

fn refresh(window: HWND) {
    let before = with(|ui| ui.screen.clone());
    let after = with(|ui| {
        ui.go_on();
        (ui.screen.clone(), ui.next, ui.stop)
    });
    let (Some(before), Some((after, next, stop))) = (before, after) else {
        return;
    };
    guard::WINDOW.alive();
    if before == after {
        return;
    }
    paint::again(window);
    if (before.next, before.stop) != (after.next, after.stop) {
        // SAFETY: windows of this thread.
        unsafe {
            ShowWindow(
                next,
                if after.next.is_empty() {
                    SW_HIDE
                } else {
                    SW_SHOW
                },
            )
        };
        paint::again(next);
        paint::again(stop);
    }
}

/// Ends the measurement, whatever page is shown.
fn stop_now() {
    with(|ui| {
        ui.guide.stop();
        ui.end();
    });
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_TIMER => refresh(window),
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let shown = with(|ui| (ui.style.clone(), ui.screen.clone()));
            if let Some((style, screen)) = shown {
                paint::page(window, &style, &screen);
                return 0;
            }
            // SAFETY: as below.
            return unsafe { DefWindowProcW(window, message, wparam, lparam) };
        }
        WM_DRAWITEM => {
            // SAFETY: for this message Windows passes this structure.
            let item = unsafe { &*(lparam as *const DRAWITEMSTRUCT) };
            let shown = with(|ui| (ui.style.clone(), ui.screen.clone()));
            if let Some((style, screen)) = shown {
                let is_stop = item.CtlID as usize == STOP;
                let text = if is_stop { screen.stop } else { screen.next };
                paint::button(item, &style, text, is_stop);
            }
            return 1;
        }
        WM_COMMAND => {
            let over = |ui: &mut Ui| !ui.guide.measures() && ui.guide.page() != Page::Start;
            match wparam & 0xffff {
                NEXT => {
                    with(|ui| ui.guide.next(SHARED.now()));
                    refresh(window);
                }
                STOP if with(over) == Some(true) => {
                    // SAFETY: the window of this thread.
                    unsafe { DestroyWindow(window) };
                }
                STOP => {
                    stop_now();
                    refresh(window);
                }
                _ => {}
            }
        }
        // The PC goes to sleep: nothing may still be measured when it wakes.
        WM_POWERBROADCAST if wparam == PBT_APMSUSPEND as usize => {
            stop_now();
            return 1;
        }
        WM_ENDSESSION if wparam != 0 => stop_now(),
        WM_CLOSE => {
            stop_now();
            // SAFETY: the window of this thread.
            unsafe { DestroyWindow(window) };
        }
        // SAFETY: ends the message loop of this thread.
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        // SAFETY: hands on exactly what was received.
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    0
}
