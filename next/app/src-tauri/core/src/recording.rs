//! A recording for a file. The user was asked before; see `KeptDialogs.tsx`.

use std::path::{Path, PathBuf};

use crate::{replace, Refusal};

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
        match replace::create(&path, text, 0o600) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && number < 10_000 => {
                number += 1
            }
            Err(e) => return Err(Refusal::files(format!("{}: {e}", path.display()))),
        }
    }
}
