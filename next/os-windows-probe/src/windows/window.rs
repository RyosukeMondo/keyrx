//! The window: shows the page of the guide, starts and ends the measuring
//! process. This process has neither hook nor Raw Input.
//! It works with the mouse alone and lets no key message through, so typing
//! can neither press a button nor leave a letter anywhere.

use std::cell::RefCell;
use std::ptr::null_mut;
use std::rc::Rc;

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

use super::child::Child;
use super::paint::{self, Button, Style};
use super::{fault, front, guard, now, processes, wide};
use crate::board::{Board, State};
use crate::file;
use crate::guide::{Guide, Page, View, SECOND};
use crate::result::Outcome;
use crate::text::{failed, screen, Screen};
use crate::Micros;

const TICK_MS: u32 = 100;

/// The measuring process shows that it lives ten times a second.
const NO_SIGN: Micros = 3 * SECOND;

struct Ui {
    window: HWND,
    buttons: [HWND; 3],
    style: Rc<Style>,
    guide: Guide,
    view: View,
    screen: Rc<Screen>,
    child: Option<Child>,
    /// The try of the check `child` was started for.
    child_of: u32,
    /// The counts of the last measuring process; they stay when it ends.
    board: Option<&'static Board>,
    /// Its last sign of life, and when it came.
    sign: (u32, Micros),
    looked: Option<Micros>,
    /// The result, or why it failed.
    said: String,
    saved: String,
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
        let button = |button: Button| {
            let [x, y, w, h] = style.button(button);
            let class = wide("BUTTON");
            let look = WS_CHILD | WS_VISIBLE | BS_OWNERDRAW as u32;
            let (id, none) = (button as usize as *mut _, std::ptr::null());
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
        let buttons = [Button::Next, Button::Save, Button::Stop].map(button);
        if buttons.iter().any(|b| b.is_null()) {
            return Err("ボタンを作れないので、測定しません。".to_owned());
        }
        let mut ui = Ui {
            window,
            buttons,
            style: Rc::new(style),
            guide: Guide::default(),
            view: View::default(),
            screen: Rc::default(),
            child: None,
            child_of: 0,
            board: None,
            sign: (0, 0),
            looked: None,
            said: String::new(),
            saved: String::new(),
        };
        ui.go_on();
        let screen = ui.screen.clone();
        UI.with(|place| *place.borrow_mut() = Some(ui));
        show_buttons(&buttons, &screen);
        Ok(window)
    }
}

impl Ui {
    /// Brings everything in line with the time and the page of the guide.
    fn go_on(&mut self) {
        let now = now();
        self.look(now);
        self.follow_child(now);
        self.guide.tick(now, &self.view);
        if self.guide.measures() && (self.child.is_none() || self.child_of != self.guide.tries()) {
            self.start(now);
        }
        if let Some(child) = &self.child {
            child.board.set_phase(self.guide.phase());
            child.board.window_lives();
        }
        if self.guide.phase().is_some() {
            fault::at("window");
        }
        if !self.guide.measures() && self.child.is_some() {
            self.end();
            if self.guide.page() == Page::Done {
                self.finish();
            }
        }
        self.screen = Rc::new(screen(
            &self.guide,
            &self.view,
            now,
            &self.said,
            &self.saved,
        ));
    }

    fn look(&mut self, now: Micros) {
        if self.looked.is_none_or(|at| now - at >= SECOND) {
            self.looked = Some(now);
            self.view.remappers = processes::remappers();
        }
        self.view.front = front() == self.window as u64;
        self.view.counts = self.board.map(Board::counts).unwrap_or_default();
    }

    /// Notices the way out, and a measuring process that is gone or silent.
    fn follow_child(&mut self, now: Micros) {
        let Some(child) = &self.child else {
            return;
        };
        if child.board.way_out() {
            return self.guide.stop();
        }
        let beat = child.board.beat();
        if beat != self.sign.0 {
            self.sign = (beat, now);
        }
        let silent = now - self.sign.1 > NO_SIGN && !fault::asked("one-process");
        let refused = |what, why| format!("Windowsが{what}を許しませんでした(番号 {why})。");
        let why = match (child.ended(), child.board.state()) {
            (_, State::NoHook(why)) => refused("キーを見ること(hook)", why),
            (_, State::NoRaw(why)) => refused("Raw Input", why),
            (Some(code), _) => format!("測る側のプログラムが、途中で終わりました(番号 {code})。"),
            (None, _) if silent => "測る側のプログラムが、返事をしなくなりました。".to_owned(),
            _ => return,
        };
        self.fail(&why);
    }

    fn fail(&mut self, why: &str) {
        self.said = failed(why);
        self.guide.fail();
    }

    fn start(&mut self, now: Micros) {
        self.end();
        self.child_of = self.guide.tries();
        self.saved.clear();
        self.view.counts = Default::default();
        self.sign = (0, now);
        match Child::start() {
            Ok(child) => {
                child.board.show_window(self.window as u64);
                self.board = Some(child.board);
                self.child = Some(child);
            }
            Err(why) => self.fail(&format!(
                "測る側のプログラムを始められませんでした(番号 {why})。"
            )),
        }
    }

    /// When this returns nothing looks at keys any more.
    fn end(&mut self) {
        if let Some(child) = self.child.take() {
            child.end();
        }
    }

    fn outcome(&self) -> Outcome {
        Outcome {
            counts: self.board.map(Board::counts).unwrap_or_default(),
            buses: self.board.map(Board::keyboards).unwrap_or_default(),
            keyboards: self.guide.keyboards(),
            remappers: self.guide.ran_along().to_vec(),
            tries: self.guide.tries(),
        }
    }

    /// Writes the result next to the program and says what came out.
    fn finish(&mut self) {
        let outcome = self.outcome();
        let place = match save(file::RESULT, &outcome.text(true)) {
            Some(path) => {
                format!("結果のファイル(メモ帳で読めます。回数だけが入っています):\n{path}")
            }
            None => "結果のファイルは書けませんでした。この画面を写真に撮ってください。".to_owned(),
        };
        self.said = format!("{}\n\n{place}", outcome.sentence());
    }

    /// The button "save": what was counted so far.
    fn record(&mut self) {
        if self.saved.is_empty() && !self.screen.save.is_empty() {
            let path = save(file::RECORD, &self.outcome().text(false));
            self.saved = path.map_or("できませんでした".to_owned(), |path| {
                path.rsplit(['\\', '/'])
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            });
        }
    }
}

/// The place of the new file, next to the program.
fn save(name: &str, text: &str) -> Option<String> {
    let program = std::env::current_exe().ok()?;
    let path = file::save(program.parent()?, name, text).ok()?;
    Some(path.display().to_string())
}

fn show_buttons(buttons: &[HWND; 3], screen: &Screen) {
    for (button, text) in buttons.iter().zip([screen.next, screen.save, screen.stop]) {
        // SAFETY: windows of this thread.
        unsafe { ShowWindow(*button, if text.is_empty() { SW_HIDE } else { SW_SHOW }) };
        paint::again(*button);
    }
}

fn refresh(window: HWND) {
    let before = with(|ui| ui.screen.clone());
    let after = with(|ui| {
        ui.go_on();
        (ui.screen.clone(), ui.buttons)
    });
    let (Some(before), Some((after, buttons))) = (before, after) else {
        return;
    };
    guard::WINDOW.alive();
    if before == after {
        return;
    }
    paint::again(window);
    let texts = |s: &Screen| [s.next, s.save, s.stop];
    if texts(&before) != texts(&after) {
        show_buttons(&buttons, &after);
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
                let is = |button| item.CtlID == button as u32;
                let text = match () {
                    () if is(Button::Next) => screen.next,
                    () if is(Button::Save) => screen.save,
                    () => screen.stop,
                };
                paint::button(item, &style, text, is(Button::Stop));
            }
            return 1;
        }
        WM_COMMAND => {
            let over =
                |ui: &mut Ui| matches!(ui.guide.page(), Page::Done | Page::Stopped | Page::Failed);
            let is = |button| wparam & 0xffff == button as usize;
            if is(Button::Next) {
                with(|ui| ui.guide.next(now(), &ui.view));
            } else if is(Button::Save) {
                with(Ui::record);
            } else if with(over) == Some(true) {
                // SAFETY: the window of this thread.
                unsafe { DestroyWindow(window) };
                return 0;
            } else {
                stop_now();
            }
            refresh(window);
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
