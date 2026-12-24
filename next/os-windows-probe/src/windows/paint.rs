//! Draws the page and the two buttons.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{COLORREF, HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush,
    DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetDC, GetDeviceCaps, InvalidateRect,
    ReleaseDC, SelectObject, SetBkMode, SetTextColor, DEFAULT_CHARSET, DT_CENTER, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, FW_BOLD, FW_NORMAL, HDC, HFONT, LOGPIXELSY,
    PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_SELECTED};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, GetClientRect, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
};

use super::wide;
use crate::text::Screen;

const WIDTH: i32 = 760;
const HEIGHT: i32 = 580;
/// Title bar and task bar, with some room.
const ROUND_IT: i32 = 140;
const MARGIN: i32 = 28;

const WHITE: COLORREF = rgb(255, 255, 255);
const INK: COLORREF = rgb(30, 30, 30);
const QUIET: COLORREF = rgb(95, 95, 95);
const RED: COLORREF = rgb(190, 30, 30);
const RED_PRESSED: COLORREF = rgb(140, 15, 15);
const BLUE: COLORREF = rgb(20, 90, 170);
const BLUE_PRESSED: COLORREF = rgb(10, 60, 125);

const fn rgb(r: u32, g: u32, b: u32) -> COLORREF {
    r | g << 8 | b << 16
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Next = 1,
    Save,
    Stop,
}

/// Letters and sizes for the screen this program started on.
pub struct Style {
    dpi: i32,
    title: HFONT,
    body: HFONT,
    count: HFONT,
}

impl Style {
    pub fn new() -> Self {
        // SAFETY: the device context of the screen is given back at once.
        let dpi = unsafe {
            let screen = GetDC(null_mut());
            let dpi = GetDeviceCaps(screen, LOGPIXELSY as i32);
            ReleaseDC(null_mut(), screen);
            // The buttons stay above the task bar on a low screen.
            let fits = GetSystemMetrics(SM_CYSCREEN) * 96 / (HEIGHT + ROUND_IT);
            dpi.max(96).min(fits.max(72))
        };
        let font = |size: i32, weight: u32| {
            let name = wide("Yu Gothic UI");
            // SAFETY: the name ends with zero and lives until the call returns.
            unsafe {
                CreateFontW(
                    -size * dpi / 96,
                    0,
                    0,
                    0,
                    weight as i32,
                    0,
                    0,
                    0,
                    u32::from(DEFAULT_CHARSET),
                    0,
                    0,
                    0,
                    0,
                    name.as_ptr(),
                )
            }
        };
        Self {
            dpi,
            title: font(28, FW_BOLD),
            body: font(18, FW_NORMAL),
            count: font(24, FW_BOLD),
        }
    }

    fn size(&self, at_96: i32) -> i32 {
        at_96 * self.dpi / 96
    }

    pub fn window_size(&self, look: u32) -> (i32, i32) {
        let mut all = RECT {
            left: 0,
            top: 0,
            right: self.size(WIDTH),
            bottom: self.size(HEIGHT),
        };
        // SAFETY: changes only the rectangle that is passed.
        unsafe { AdjustWindowRectEx(&mut all, look, 0, 0) };
        (all.right - all.left, all.bottom - all.top)
    }

    /// Left, top, width and height of the buttons "next", "save" and "stop".
    pub fn button(&self, button: Button) -> [i32; 4] {
        let (left, width) = match button {
            Button::Next => (MARGIN, 250),
            Button::Save => (290, 176),
            Button::Stop => (482, 250),
        };
        [left, 478, width, 76].map(|n| self.size(n))
    }
}

pub fn middle(width: i32, height: i32) -> (i32, i32) {
    // SAFETY: only asks for numbers.
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    (((w - width) / 2).max(0), ((h - height) / 2).max(0))
}

pub fn again(window: HWND) {
    // SAFETY: only marks the window as to be drawn.
    unsafe { InvalidateRect(window, std::ptr::null(), 0) };
}

fn fill(dc: HDC, place: &RECT, color: COLORREF) {
    // SAFETY: the brush is deleted after its only use.
    unsafe {
        let brush = CreateSolidBrush(color);
        FillRect(dc, place, brush);
        DeleteObject(brush);
    }
}

fn write(dc: HDC, font: HFONT, color: COLORREF, text: &str, mut place: RECT, how: u32) {
    // Ends with zero, so that even an empty text is memory Windows may read.
    let text = wide(text);
    let length = i32::try_from(text.len() - 1).unwrap_or(0);
    // SAFETY: the text has the length that is passed; the old font is put back.
    unsafe {
        let old = SelectObject(dc, font);
        SetTextColor(dc, color);
        SetBkMode(dc, TRANSPARENT as i32);
        DrawTextW(dc, text.as_ptr(), length, &mut place, how | DT_NOPREFIX);
        SelectObject(dc, old);
    }
}

/// Draws into memory first, so the window does not flicker.
pub fn page(window: HWND, style: &Style, screen: &Screen) {
    // SAFETY: everything made here is deleted or given back here.
    unsafe {
        let mut paint: PAINTSTRUCT = std::mem::zeroed();
        let to = BeginPaint(window, &mut paint);
        let mut all: RECT = std::mem::zeroed();
        GetClientRect(window, &mut all);
        let dc = CreateCompatibleDC(to);
        let picture = CreateCompatibleBitmap(to, all.right, all.bottom);
        let old = SelectObject(dc, picture);
        fill(dc, &all, WHITE);
        let row = |top: i32, bottom: i32| RECT {
            left: style.size(MARGIN),
            top: style.size(top),
            right: all.right - style.size(MARGIN),
            bottom: style.size(bottom),
        };
        write(
            dc,
            style.title,
            INK,
            &screen.title,
            row(18, 60),
            DT_SINGLELINE,
        );
        write(
            dc,
            style.body,
            INK,
            &screen.body,
            row(66, 390),
            DT_WORDBREAK,
        );
        let count = row(396, 432);
        write(dc, style.count, BLUE, &screen.count, count, DT_SINGLELINE);
        let clock = row(440, 470);
        write(dc, style.body, QUIET, &screen.clock, clock, DT_SINGLELINE);
        BitBlt(to, 0, 0, all.right, all.bottom, dc, 0, 0, SRCCOPY);
        SelectObject(dc, old);
        DeleteObject(picture);
        DeleteDC(dc);
        EndPaint(window, &paint);
    }
}

pub fn button(item: &DRAWITEMSTRUCT, style: &Style, text: &str, stop: bool) {
    let color = match (stop, item.itemState & ODS_SELECTED != 0) {
        (true, false) => RED,
        (true, true) => RED_PRESSED,
        (false, false) => BLUE,
        (false, true) => BLUE_PRESSED,
    };
    let how = DT_SINGLELINE | DT_CENTER | DT_VCENTER;
    fill(item.hDC, &item.rcItem, color);
    write(item.hDC, style.title, WHITE, text, item.rcItem, how);
}
