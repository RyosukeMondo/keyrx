//! The launcher reads the private launch URL from a pipe, never from a log.
#[cfg(any(target_os = "macos", test))]
mod editor;
use keyrx_settings as http;

use serde_json::Value;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const ASSETS: &[(&str, &str, &[u8])] = &[
    (
        "/",
        "text/html; charset=utf-8",
        include_bytes!("../../dist-viewer/index.html"),
    ),
    (
        "/view.js",
        "text/javascript",
        include_bytes!("../../dist-viewer/view.js"),
    ),
    (
        "/view.css",
        "text/css",
        include_bytes!("../../dist-viewer/view.css"),
    ),
];

// The browser cannot select a program, arguments, file or profile.
fn rules(exe: &Path) -> Option<Value> {
    let mut command = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let reply = command
        .args(["--json", "rules"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !reply.status.success() {
        return None;
    }
    let data: Value = serde_json::from_slice(&reply.stdout).ok()?;
    let text = data.get("ok")?.get("text")?.as_str()?;
    if text.trim().is_empty() {
        return None;
    }
    Some(Value::from(text))
}

fn main() -> io::Result<()> {
    use std::io::IsTerminal;
    let cli = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_file())
        .ok_or_else(|| io::Error::other("Expected the absolute path to keyrx"))?;
    if io::stdout().is_terminal() {
        return Err(io::Error::other("Use the menu or the browser launcher"));
    }
    #[cfg(target_os = "macos")]
    if std::env::args_os().nth(2).as_deref() == Some(std::ffi::OsStr::new("--edit")) {
        const EDIT: &[(&str, &str, &[u8])] = &[
            (
                "/",
                "text/html; charset=utf-8",
                include_bytes!("../../dist-viewer/index.html"),
            ),
            (
                "/view.js",
                "text/javascript",
                include_bytes!("../../dist-viewer/edit.js"),
            ),
            (
                "/view.css",
                "text/css",
                include_bytes!("../../dist-viewer/edit.css"),
            ),
        ];
        let editor = editor::Editor::default();
        return http::serve_with(
            http::Access::FileEditor,
            |url| writeln!(io::stdout().lock(), "{url}").is_ok(),
            EDIT,
            |path, _, _, data| match path {
                "/current" => rules(&cli).unwrap_or(Value::Null),
                _ => editor.call(path, data.as_bytes()),
            },
        );
    }
    http::serve_with(
        http::Access::ReadOnly,
        |url| writeln!(io::stdout().lock(), "{url}").is_ok(),
        ASSETS,
        |_, _, _, _| rules(&cli).unwrap_or(Value::Null),
    )
}
