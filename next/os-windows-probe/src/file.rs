//! The files this program writes: the result, and a record if asked.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::{Path, PathBuf};

pub const RESULT: &str = "キーボード測定結果";
pub const RECORD: &str = "キーボード測定の記録";
const MOST: u32 = 99;

/// Writes a new file into `dir` and gives its place. Never touches a file
/// that is there already.
///
/// # Errors
/// If the folder cannot be written to.
pub fn save(dir: &Path, name: &str, text: &str) -> std::io::Result<PathBuf> {
    let mut number = 1;
    loop {
        let file = match number {
            1 => format!("{name}.txt"),
            _ => format!("{name}-{number}.txt"),
        };
        let path = dir.join(file);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                // The mark at the start makes every Windows program read it as UTF-8.
                file.write_all(format!("\u{feff}{text}").as_bytes())?;
                return Ok(path);
            }
            Err(why) if why.kind() == std::io::ErrorKind::AlreadyExists && number < MOST => {
                number += 1;
            }
            Err(why) => return Err(why),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_there_stays_as_it_is() {
        let dir = std::env::temp_dir().join(format!("keyrx-probe-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let first = save(&dir, RESULT, "one").unwrap();
        let second = save(&dir, RESULT, "two").unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "\u{feff}one");
        assert_eq!(std::fs::read_to_string(&second).unwrap(), "\u{feff}two");
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(save(&dir, RESULT, "three").is_err());
    }
}
