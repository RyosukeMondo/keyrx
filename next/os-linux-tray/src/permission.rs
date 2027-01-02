//! The one permission that Linux asks for: an administrator names the keyboard
//! once. Everything of it is in `keyrx-setup` (`next/os-linux/system`), which
//! also works in a terminal.

use std::process::{Command, Output};

use keyrx_os_windows_tray::words::Words;

use crate::service;

/// Beside this program in a package.
const SETUP: &str = "/usr/bin/keyrx-setup";

fn run(program: &str, arguments: &[&str]) -> Option<Output> {
    Command::new(program).args(arguments).output().ok()
}

/// Lets the user choose with the small windows of GNOME or KDE. `Err`: neither
/// is there. `Ok(None)`: the user chose nothing.
fn choose(keyboards: &[String], words: Words) -> Result<Option<String>, ()> {
    if let [one] = keyboards {
        return Ok(Some(one.clone()));
    }
    let text = words.pick(
        "Which keyboard shall keyrx change?",
        "どのキーボードの入力を変換しますか？",
    );
    let names = || keyboards.iter().map(String::as_str);
    let of_gnome = [
        "--list",
        "--title=KeyRx",
        "--text",
        text,
        "--column=",
        "--hide-header",
    ];
    let of_gnome: Vec<_> = of_gnome.into_iter().chain(names()).collect();
    // A name for the program, and the same one to read.
    let of_kde = ["--title", "KeyRx", "--menu", text];
    let of_kde: Vec<_> = of_kde
        .into_iter()
        .chain(names().flat_map(|name| [name, name]))
        .collect();
    let chosen = run("zenity", &of_gnome).or_else(|| run("kdialog", &of_kde));
    let chosen = chosen.ok_or(())?;
    let name = String::from_utf8_lossy(&chosen.stdout)
        .trim_end()
        .to_owned();
    Ok(keyboards.iter().find(|k| **k == name).cloned())
}

/// Asks which keyboard, then for the permission.
///
/// # Errors
///
/// What is wrong, for the user. `Ok(false)`: the user does not want to.
pub fn ask(keyboards: &[String], words: Words) -> Result<bool, String> {
    if keyboards.is_empty() {
        let text = words.pick("No keyboard was found.", "キーボードが見つかりません。");
        return Err(text.into());
    }
    match choose(keyboards, words) {
        Ok(Some(name)) => ask_for(&name, words),
        Ok(None) => Ok(false),
        Err(()) => Err(words
            .pick(
                "There are several keyboards. Say in a terminal which one: keyrx-setup \"NAME\"",
                "キーボードが複数あります。端末で次のように指定してください: keyrx-setup \"名前\"",
            )
            .into()),
    }
}

/// The desktop asks for the password of an administrator, once.
///
/// # Errors
///
/// What is wrong, for the user.
pub fn ask_for(keyboard: &str, words: Words) -> Result<bool, String> {
    // How `pkexec` says that the user closed the window.
    const DISMISSED: i32 = 126;
    let done = run("pkexec", &[SETUP, "--", keyboard]);
    let done = done.ok_or_else(|| {
        let text = words.pick(
            "This computer has no pkexec. Run in a terminal: sudo keyrx-setup",
            "pkexec がありません。端末で sudo keyrx-setup を実行してください。",
        );
        text.to_owned()
    })?;
    match done.status.code() {
        Some(0) => service::use_first_layout().map(|()| true),
        Some(DISMISSED) => Ok(false),
        _ => Err(String::from_utf8_lossy(&done.stderr).trim().to_owned()),
    }
}
