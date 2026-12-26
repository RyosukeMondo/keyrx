//! A recording for a file. The user was asked before; see `KeptDialogs.tsx`.

use std::path::{Path, PathBuf};

use crate::{replace, Refusal};

/// Writes `text` to a new file in `folder` that only this user can read, and
/// answers where it is. What was typed under other rules `before`, oldest
/// first, goes to files beside it: `keyrx-recording.before-1.jsonl` and so on,
/// as `keyrx record` numbers them.
///
/// # Errors
///
/// When it cannot be written; then none of them is there.
pub fn save(folder: &Path, text: &str, before: &[String]) -> Result<PathBuf, Refusal> {
    let path = |number: u32, part: usize| {
        let more = if number == 1 {
            String::new()
        } else {
            format!("-{number}")
        };
        let part = if part == 0 {
            String::new()
        } else {
            format!(".before-{part}")
        };
        folder.join(format!("keyrx-recording{more}{part}.jsonl"))
    };
    let mut number = 1;
    loop {
        let texts = std::iter::once(text).chain(before.iter().map(String::as_str));
        let mut made: Vec<PathBuf> = Vec::new();
        let failed = texts.enumerate().find_map(|(part, text)| {
            let path = path(number, part);
            let error = replace::create(&path, text, 0o600).err();
            if error.is_none() {
                made.push(path.clone());
            }
            error.map(|e| (path, e))
        });
        let Some((at, e)) = failed else {
            return Ok(path(number, 0));
        };
        // Only those that were made just now.
        for path in &made {
            let _ = std::fs::remove_file(path);
        }
        if e.kind() != std::io::ErrorKind::AlreadyExists || number >= 10_000 {
            return Err(Refusal::files(format!("{}: {e}", at.display())));
        }
        number += 1;
    }
}
