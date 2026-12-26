//! Opening a profile at its line, in the user's own editor.

use std::path::Path;
use std::process::{Command, Stdio};

use crate::Refusal;

/// Editors with a window, and how each is told the line. The last one opens
/// the file without it.
const KNOWN: &[(&str, &[&str])] = &[
    ("code", &["--goto", "{file}:{line}"]),
    ("codium", &["--goto", "{file}:{line}"]),
    ("kate", &["--line", "{line}", "{file}"]),
    ("gedit", &["+{line}", "{file}"]),
    ("gvim", &["+{line}", "{file}"]),
    ("xdg-open", &["{file}"]),
    // macOS: the program chosen for text files, since nothing is for .rhai.
    ("open", &["-t", "{file}"]),
];

/// The program and its words. `chosen` is the variable `KEYRX_EDITOR`, like
/// `code --goto {file}:{line}`; there is no shell in between.
#[must_use]
pub fn command(
    chosen: Option<&str>,
    file: &str,
    line: u32,
    there: impl Fn(&str) -> bool,
) -> Option<Vec<String>> {
    let line = line.max(1).to_string();
    // The file last: its name may contain anything.
    let fill = |word: &str| word.replace("{line}", &line).replace("{file}", file);
    if let Some(chosen) = chosen.filter(|c| !c.trim().is_empty()) {
        let mut words: Vec<_> = chosen.split_whitespace().map(fill).collect();
        if !chosen.contains("{file}") {
            words.push(file.to_owned());
        }
        return Some(words);
    }
    let (program, words) = KNOWN.iter().find(|(program, _)| there(program))?;
    let program = std::iter::once((*program).to_owned());
    Some(program.chain(words.iter().map(|w| fill(w))).collect())
}

fn on_path(program: &str) -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|folder| folder.join(program).is_file())
}

/// # Errors
///
/// When there is no editor or it does not start.
pub fn open(file: &Path, line: u32) -> Result<(), Refusal> {
    let refuse = |why: String| Refusal::new("no_editor", why);
    let chosen = std::env::var("KEYRX_EDITOR").ok();
    let words = command(chosen.as_deref(), &file.to_string_lossy(), line, on_path);
    let words = words.ok_or_else(|| refuse("no editor found; set KEYRX_EDITOR".into()))?;
    let (program, rest) = words
        .split_first()
        .ok_or_else(|| refuse("KEYRX_EDITOR is empty".into()))?;
    let mut editor = Command::new(program);
    editor
        .args(rest)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut running = editor
        .spawn()
        .map_err(|e| refuse(format!("{program}: {e}")))?;
    std::thread::spawn(move || running.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn the_line_is_told_in_the_words_of_each_editor() {
        let kate = command(None, "/p/a b.rhai", 7, |p| p == "kate" || p == "xdg-open");
        assert_eq!(kate.unwrap(), ["kate", "--line", "7", "/p/a b.rhai"]);
        let mac = command(None, "/p/a.rhai", 7, |p| p == "open");
        assert_eq!(mac.unwrap(), ["open", "-t", "/p/a.rhai"]);
        assert_eq!(command(None, "/p/a", 7, |_| false), None);
        let own = command(Some("ed -n {line}"), "/p/$(x); y", 0, |_| false);
        assert_eq!(own.unwrap(), ["ed", "-n", "1", "/p/$(x); y"]);
        let strange = command(Some("ed {file}"), "/p/{line}", 3, |_| false);
        assert_eq!(strange.unwrap(), ["ed", "/p/{line}"]);
    }
}
