//! The Mac menu opens the same viewer and authenticated endpoints as the
//! Windows tray. Only the user, socket, and keyboard safety policy differ.
use keyrx_host::client::Client;
use keyrx_os_windows_tray::viewer::{Cancellation, Consent, EditPolicy, Viewer, ASSETS};
use nix::unistd::geteuid;
use serde_json::Value;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const PROFILE: &str = "dvorak_jis_layers.toml";
const PROTECTED: &[&str] = &[
    "LMeta", "Escape", "LCtrl", "RCtrl", "LShift", "RShift", "LAlt", "RAlt", "RMeta", "Delete",
    "Num2", "F7", "F1", "F2", "F5", "B", "V",
];
const BAD: &str = "所有者、権限、設定ファイルを確認してください。";

fn owned(path: &Path) -> io::Result<fs::Metadata> {
    let m = fs::symlink_metadata(path)?;
    if m.uid() != geteuid().as_raw() || m.mode() & 0o022 != 0 || path.canonicalize()? != path {
        return Err(io::Error::other(BAD));
    }
    Ok(m)
}

struct Mac {
    file: PathBuf,
    review: PathBuf,
}

impl Mac {
    fn check(&self, path: &Path) -> Result<(), String> {
        if self.file != path
            || path.with_extension("rhai").symlink_metadata().is_ok()
            || !owned(path).is_ok_and(|m| m.is_file() && m.nlink() == 1)
        {
            return Err(BAD.into());
        }
        if self.review.join("pending.json").symlink_metadata().is_ok() {
            return Err("先にデスクトップの確認待ちの案を解決してください。".into());
        }
        Ok(())
    }
}

impl EditPolicy for Mac {
    fn review(&self, path: &Path, before: &str, after: &str) -> Result<(), String> {
        self.check(path)?;
        validate(before, after)
    }

    fn lock(&self, path: &Path) -> Result<File, String> {
        let acquire = || -> io::Result<File> {
            if !self.review.exists() {
                fs::DirBuilder::new().mode(0o700).create(&self.review)?;
            }
            owned(&self.review)?;
            let file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .mode(0o600)
                .custom_flags(nix::libc::O_NOFOLLOW)
                .open(self.review.join("lock"))?;
            let m = file.metadata()?;
            if !m.is_file()
                || m.nlink() != 1
                || m.uid() != geteuid().as_raw()
                || m.mode() & 0o022 != 0
            {
                return Err(io::Error::other(BAD));
            }
            file.try_lock().map_err(io::Error::from)?;
            Ok(file)
        };
        let lock = acquire().map_err(|_| "別の画面が保存中か、控えの権限が正しくありません。")?;
        self.check(path)?;
        Ok(lock)
    }
}

fn tap(action: &Value) -> Option<Vec<&str>> {
    let mut keys = match action["do"].as_str()? {
        "keys" => &action["keys"],
        "tap_hold" => &action["tap"],
        _ => return None,
    }
    .as_array()?
    .iter()
    .filter_map(Value::as_str)
    .collect::<Vec<_>>();
    if keys.is_empty() {
        return None;
    }
    let last = keys.len() - 1;
    keys[..last].sort_unstable();
    Some(keys)
}

fn base(map: &Value) -> std::collections::BTreeSet<&str> {
    let mut required = std::collections::BTreeSet::new();
    for rule in map["keyboards"][0]["rules"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if rule["when"].as_array().is_some_and(|a| !a.is_empty())
            || rule["with"].as_array().is_some_and(|a| !a.is_empty())
        {
            continue;
        }
        let a = &rule["action"];
        if let Some(layer) = a["hold"]["layer"].as_str().or_else(|| a["layer"].as_str()) {
            required.insert(layer);
        }
        let out = if a["do"] == "keys" {
            &a["keys"]
        } else {
            &a["tap"]
        };
        if let Some([key]) = out.as_array().map(Vec::as_slice) {
            if let Some(name) = key.as_str() {
                if name.len() == 1
                    || matches!(
                        name,
                        "Enter"
                            | "Backspace"
                            | "Escape"
                            | "Space"
                            | "Tab"
                            | "LCtrl"
                            | "LMeta"
                            | "LShift"
                    )
                {
                    required.insert(name);
                }
            }
        }
    }
    required
}

fn validate(before: &str, after: &str) -> Result<(), String> {
    let parse = |text: &str| serde_json::from_str::<Value>(text).map_err(|_| BAD.to_owned());
    let old = keyrx_web::keymap_of(before.trim_start_matches('\u{feff}'))?;
    let new = keyrx_web::keymap_of(after.trim_start_matches('\u{feff}'))?;
    let changes = parse(&keyrx_web::changes(&old, &new)?)?;
    let updated = parse(&new)?;
    for c in changes.as_array().ok_or(BAD)? {
        let protected = |k: &Value| k.as_str().is_none_or(|s| PROTECTED.contains(&s));
        if c["what"] != "rule"
            || protected(&c["key"])
            || c["with"]
                .as_array()
                .is_some_and(|a| a.iter().any(protected))
        {
            return Err("左⌘・緊急停止などの保護キーは変更できません。".into());
        }
        let Some(output) = tap(&c["now"]) else {
            continue;
        };
        if tap(&c["was"]).as_ref() == Some(&output) {
            continue;
        }
        for block in updated["keyboards"].as_array().ok_or(BAD)? {
            if block["match"] != c["match"] {
                continue;
            }
            for rule in block["rules"].as_array().ok_or(BAD)? {
                if rule["when"] == c["when"]
                    && rule["key"] != c["key"]
                    && tap(&rule["action"]).as_ref() == Some(&output)
                {
                    return Err("同じ条件の別キーと出力が重複します。".into());
                }
            }
        }
    }
    if !base(&parse(&old)?).is_subset(&base(&updated)) {
        return Err("基本入力か層への入口が失われます。交換を使ってください。".into());
    }
    Ok(())
}

pub fn serve() -> io::Result<()> {
    #[cfg(not(feature = "fixture"))]
    let home = nix::unistd::User::from_uid(geteuid())?
        .ok_or_else(|| io::Error::other(BAD))?
        .dir;
    // Only a separate fixture binary may open a disposable sibling directory.
    #[cfg(feature = "fixture")]
    let home = std::env::current_exe()?
        .parent()
        .ok_or_else(|| io::Error::other(BAD))?
        .join("fixture");
    if home != std::env::home_dir().unwrap_or_default() || !home.is_absolute() {
        return Err(io::Error::other(BAD));
    }
    let folder = home.join(".config/keyrx-next/profiles");
    let review = home.join(".local/state/keyrx-layout");
    let socket = home.join(".local/state/keyrx-next/control.sock");
    let file = folder.join(PROFILE);
    let source = folder.clone();
    let connect = move || {
        let m = owned(&socket)?;
        if !m.file_type().is_socket() || m.mode() & 0o077 != 0 || !owned(&source)?.is_dir() {
            return Err(io::Error::other(BAD));
        }
        Client::connect(&socket)
    };
    let page = Viewer::new(folder, connect, None::<fn(Consent, Cancellation) -> bool>)
        .with_policy(Mac { file, review });
    keyrx_settings::serve(
        |url| writeln!(io::stdout().lock(), "{url}").is_ok(),
        ASSETS,
        move |path, attempt, revision, data| page.handle(path, attempt, revision, data),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = "version = 1\n[[keyboard]]\n[keyboard.keys]\nLMeta = \"LMeta\"\nEscape = \"Escape\"\nW = \"A\"\nE = \"O\"\nS = \"F10\"\nD = \"Num0\"\n";
    #[test]
    fn previously_reachable_layers_and_chord_members_are_protected() {
        let before = SOURCE.replace(
            "S = \"F10\"",
            "S = { tap = \"F10\", hold_layer = \"lower\" }",
        );
        assert!(keyrx_web::keymap_of(&before).is_ok());
        assert!(validate(&before, SOURCE).is_err());
        let chord = SOURCE.to_owned() + "\"D+LMeta\" = \"Right\"\n";
        assert!(validate(SOURCE, &chord).is_err());
    }

    #[test]
    fn validates_the_result_including_restores() {
        for (a, b) in [
            ("LMeta", "Left"),
            ("Escape", "Left"),
            ("A", "Left"),
            ("F10", "Num0"),
        ] {
            let after = SOURCE.replace(&format!("\"{a}\""), &format!("\"{b}\""));
            assert!(validate(SOURCE, &after).is_err(), "{a}");
        }
        assert!(validate(SOURCE, &SOURCE.replace("F10", "Home")).is_ok());
    }
}
