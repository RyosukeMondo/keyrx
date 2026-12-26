//! The menu of macOS. The usual one ends the program at Command+Q without
//! asking about changes that are not applied; this one closes the window, which
//! asks. Without the menu "Edit", copying and pasting do not work in the page.

use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Manager, Runtime};

const QUIT: &str = "quit";

pub fn menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let quit = MenuItemBuilder::with_id(QUIT, "Quit keyrx").accelerator("Cmd+Q");
    let keyrx = SubmenuBuilder::new(app, "keyrx")
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .item(&quit.build(app)?)
        .build()?;
    let edit = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .build()?;
    let window = SubmenuBuilder::new(app, "Window")
        .minimize()
        .close_window()
        .build()?;
    MenuBuilder::new(app)
        .items(&[&keyrx, &edit, &window])
        .build()
}

pub fn chosen<R: Runtime>(app: &AppHandle<R>, id: &str) {
    if id == QUIT {
        for window in app.webview_windows().into_values() {
            // It may ask, so it has to be seen.
            let _ = window.unminimize();
            let _ = window.set_focus();
            let _ = window.close();
        }
    }
}
