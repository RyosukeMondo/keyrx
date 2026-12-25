//! Names every command, so that the window may use these and no other.

fn main() {
    let commands = tauri_build::AppManifest::new().commands(&[
        "ask",
        "plain_keys",
        "try_text",
        "read_profile",
        "read_script",
        "create_profile",
        "open_in_editor",
        "save_recording",
        "hold_window",
        "leave",
    ]);
    let all = tauri_build::Attributes::new().app_manifest(commands);
    if let Err(e) = tauri_build::try_build(all) {
        println!("cargo::error={e:#}");
    }
}
