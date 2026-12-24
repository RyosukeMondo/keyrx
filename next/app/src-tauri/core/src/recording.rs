//! A recording for a file. The user was asked before; see `KeptDialogs.tsx`.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use crate::Refusal;

/// Writes `text` to a new file in `folder` that only this user can read, and
/// answers where it is.
///
/// # Errors
///
/// When it cannot be written.
pub fn save(folder: &Path, text: &str) -> Result<PathBuf, Refusal> {
    let mut number = 1;
    loop {
        let more = if number == 1 {
            String::new()
        } else {
            format!("-{number}")
        };
        let path = folder.join(format!("keyrx-recording{more}.jsonl"));
        let mut new = std::fs::OpenOptions::new();
        match new.write(true).create_new(true).mode(0o600).open(&path) {
            Ok(mut file) => {
                let written = file.write_all(text.as_bytes());
                return written
                    .map(|()| path)
                    .map_err(|e| Refusal::files(e.to_string()));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && number < 10_000 => {
                number += 1
            }
            Err(e) => return Err(Refusal::files(format!("{}: {e}", path.display()))),
        }
    }
}
