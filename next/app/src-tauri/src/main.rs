//! The window of keyrx. It draws `next/app/dist` and passes on what
//! `keyrx-app-core` allows. It opens no keyboard, no port and no web page.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "macos")]
mod menu;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use keyrx_app_core::{editor, script, Ask, Folders, Refusal, Shell, Text};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};

type Kept<'a> = State<'a, Arc<Shell>>;

/// The window has changes that would be gone with it.
#[derive(Default)]
struct Unsaved(AtomicBool);

// `async` runs each on a thread of its own: the window never waits.

#[tauri::command(async)]
fn ask(shell: Kept, request: Ask) -> Result<Value, Refusal> {
    shell.ask(&request)
}

#[tauri::command(async)]
fn plain_keys(shell: Kept, on: bool) -> Result<Value, Refusal> {
    shell.plain_keys(on)
}

#[tauri::command(async)]
fn try_text(shell: Kept, profile: String, text: String, was: String) -> Result<Value, Refusal> {
    shell.try_text(profile, &text, &was)
}

#[tauri::command(async)]
fn read_profile(shell: Kept, profile: String) -> Result<Text, Refusal> {
    shell.files.read(&profile)
}

#[tauri::command(async)]
fn read_script(shell: Kept, profile: String) -> Result<Value, Refusal> {
    let program = std::env::current_exe().map_err(|e| Refusal::new("files", e.to_string()))?;
    script::read(&program, shell.files.folder(), &shell.files.path(&profile)?)
}

#[tauri::command(async)]
fn create_profile(shell: Kept, profile: String, text: String) -> Result<(), Refusal> {
    shell.files.create(&profile, &text)
}

#[tauri::command(async)]
fn open_in_editor(
    shell: Kept,
    profile: String,
    file: Option<String>,
    line: u32,
) -> Result<(), Refusal> {
    let own = shell.files.path(&profile)?;
    let file = script::file_of(own, shell.files.folder(), file.as_deref());
    editor::open(&file, line)
}

#[tauri::command(async)]
fn save_recording(app: AppHandle, text: String, before: Vec<String>) -> Result<PathBuf, Refusal> {
    let folder = app.path().download_dir().or_else(|_| app.path().home_dir());
    let folder = folder.map_err(|e| Refusal::new("files", e.to_string()))?;
    keyrx_app_core::save_recording(&folder, &text, &before)
}

#[tauri::command]
fn hold_window(unsaved: State<Unsaved>, on: bool) {
    unsaved.0.store(on, Ordering::Relaxed);
}

/// Somebody was asked, and closes it all the same.
#[tauri::command]
fn leave(app: AppHandle) {
    app.exit(0);
}

/// Tells the window about profiles that were saved in an editor.
fn watch(app: AppHandle, shell: Arc<Shell>) {
    std::thread::spawn(move || loop {
        for profile in shell.files.changed() {
            let _ = app.emit("profile-changed", profile);
        }
        std::thread::sleep(Duration::from_secs(1));
    });
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let folders = Folders::find(|name| std::env::var_os(name)).map_err(|e| e.message)?;
    let _alone = folders.only_one().map_err(|e| e.message)?;
    let app = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let app = app
        .menu(menu::menu)
        .on_menu_event(|app, event| menu::chosen(app, event.id().as_ref()));
    let app = app
        .invoke_handler(tauri::generate_handler![
            ask,
            plain_keys,
            try_text,
            read_profile,
            read_script,
            create_profile,
            open_in_editor,
            save_recording,
            hold_window,
            leave
        ])
        .manage(Unsaved::default())
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Closed at once if nobody is there to ask.
                if window.state::<Unsaved>().0.load(Ordering::Relaxed)
                    && window.emit("close-asked", ()).is_ok()
                {
                    api.prevent_close();
                }
            }
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            let tell = move |heard| {
                let _ = handle.emit("service", heard);
            };
            let shell = Arc::new(Shell::new(&folders, tell));
            watch(app.handle().clone(), Arc::clone(&shell));
            app.manage(shell);
            Ok(())
        })
        .build(tauri::generate_context!())?;
    app.run(|app, event| {
        if let RunEvent::Exit = event {
            // The service goes back by itself when the connection closes.
            if let Some(shell) = app.try_state::<Arc<Shell>>() {
                shell.leave();
            }
        }
    });
    Ok(())
}

fn main() -> ExitCode {
    if script::answer_if_child(std::env::args_os().skip(1)) {
        return ExitCode::SUCCESS;
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("keyrx-app: {e}");
            ExitCode::FAILURE
        }
    }
}
