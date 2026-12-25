//! Files on disk, and what this computer tells about time and memory.

use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use keyrx_script::{Host, Imported, Importer};

use crate::Form;

/// The text of a file of at most `most` bytes, without a byte-order mark.
fn read(path: &Path, most: usize) -> Result<String, String> {
    let wrong = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::NotFound => "there is no such file".to_owned(),
        _ => format!("the file cannot be read: {e}"),
    };
    let about = std::fs::metadata(path).map_err(wrong)?;
    if !about.is_file() {
        return Err("this is not a file".into());
    }
    let mut bytes = Vec::new();
    let limit = u64::try_from(most).unwrap_or(u64::MAX);
    let file = std::fs::File::open(path).map_err(wrong)?;
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(wrong)?;
    if bytes.len() > most {
        return Err(format!(
            "the file is larger than {} KB, the most a profile may be",
            most / 1024
        ));
    }
    let text = String::from_utf8(bytes).map_err(|e| {
        let at = e.utf8_error().valid_up_to();
        let before = e.as_bytes().get(..at).unwrap_or_default();
        let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
        format!("the file is not UTF-8 text (line {line}); save it as UTF-8")
    })?;
    Ok(text
        .strip_prefix('\u{feff}')
        .map_or(text.clone(), str::to_owned))
}

/// Where the script `from` may mean by `path`: beside itself, or in `stdlib`
/// beside it, in this order. The files need not exist.
///
/// # Errors
///
/// When `path` leads out of the folder.
pub fn beside(from: &str, path: &str) -> Result<[PathBuf; 2], String> {
    let folder = Path::new(from).parent().unwrap_or(Path::new(""));
    let inside = inside(path)?;
    Ok([folder.join(&inside), folder.join("stdlib").join(inside)])
}

/// `path` without `./`, if it stays in its folder.
fn inside(path: &str) -> Result<PathBuf, String> {
    let parts = Path::new(path).components();
    let parts = parts.filter(|part| *part != Component::CurDir);
    let normal = parts.clone().all(|p| matches!(p, Component::Normal(_)));
    if path.is_empty() || !normal {
        return Err(format!(
            "\"{path}\" cannot be loaded; name a file beside this script or in a folder below \
             it, without \"..\" and not starting with \"/\""
        ));
    }
    Ok(parts.collect())
}

/// Finds files beside the script that asks for them, then in `stdlib` beside
/// it, then in the stdlib folders of the user and the system.
pub struct Files {
    shared: Vec<PathBuf>,
}

impl Files {
    #[must_use]
    pub fn new() -> Self {
        let mut shared = Vec::new();
        if let Some(home) = std::env::var_os("HOME") {
            shared.push(PathBuf::from(home).join(".config/keyrx/stdlib"));
        }
        if cfg!(target_os = "linux") {
            shared.push(PathBuf::from("/usr/share/keyrx/stdlib"));
        }
        Self { shared }
    }
}

impl Default for Files {
    fn default() -> Self {
        Self::new()
    }
}

impl Importer for Files {
    fn import(&self, from: &str, path: &str, most_bytes: usize) -> Result<Imported, String> {
        let mut files = beside(from, path)?.to_vec();
        let inside = inside(path)?;
        files.extend(self.shared.iter().map(|folder| folder.join(&inside)));
        let Some(file) = files.into_iter().find(|file| file.exists()) else {
            return Err(format!(
                "there is no file \"{path}\" beside this script or in a stdlib folder"
            ));
        };
        let depth = inside.components().count();
        let folder = file.ancestors().nth(depth).unwrap_or(Path::new(""));
        leads_away(folder, &file)
            .and_then(|()| read(&file, most_bytes))
            .map(|text| Imported {
                name: file.display().to_string(),
                text,
            })
            .map_err(|why| format!("\"{path}\" cannot be loaded: {why}"))
    }
}

/// The text of a profile. A link to one is fine, a link to something else that
/// only looks like one is not: messages about it would show what it says.
pub(crate) fn profile(path: &Path, form: Form, most: usize) -> Result<String, String> {
    if let Ok(real) = std::fs::canonicalize(path) {
        if Form::of(&real) != Some(form) {
            return Err(format!(
                "this is a link to something that is not a .{} file",
                form.ending()
            ));
        }
    }
    read(path, most)
}

/// A link may lead out of the folder (people keep profiles elsewhere and link
/// them), but only to another script, not to any file of the computer.
fn leads_away(folder: &Path, file: &Path) -> Result<(), String> {
    let real = |p: &Path| std::fs::canonicalize(p).map_err(|e| e.to_string());
    let folder = if folder.as_os_str().is_empty() {
        real(Path::new("."))?
    } else {
        real(folder)?
    };
    let file = real(file)?;
    let script = Form::of(&file) == Some(Form::Script);
    if file.starts_with(folder) || script {
        return Ok(());
    }
    Err(format!(
        "it is a link out of the folder to something that is not a .{} file",
        keyrx_script::FILE_ENDING
    ))
}

/// The clock and memory of this computer, with files from `importer`.
#[must_use]
pub fn here(importer: Arc<dyn Importer>) -> Host {
    let mut host = Host::only(importer);
    // A browser has no `Instant`.
    if !cfg!(target_family = "wasm") {
        let start = Instant::now();
        host.clock = Some(Arc::new(move || start.elapsed()));
    }
    host.memory = memory();
    host
}

#[cfg(target_os = "linux")]
fn memory() -> Option<Arc<dyn Fn() -> usize + Send + Sync>> {
    // Resident pages of this process; opened once, because it is read often.
    let file = std::fs::File::open("/proc/self/statm").ok()?;
    let page = rustix::param::page_size();
    let used = move || -> Option<usize> {
        use std::os::unix::fs::FileExt;
        let mut line = [0; 80];
        let length = file.read_at(&mut line, 0).ok()?;
        let text = std::str::from_utf8(line.get(..length)?).ok()?;
        let pages: usize = text.split(' ').nth(1)?.parse().ok()?;
        Some(pages * page)
    };
    Some(Arc::new(move || used().unwrap_or_default()))
}

#[cfg(target_arch = "wasm32")]
fn memory() -> Option<Arc<dyn Fn() -> usize + Send + Sync>> {
    Some(Arc::new(|| core::arch::wasm32::memory_size(0) * 65_536))
}

#[cfg(not(any(target_os = "linux", target_arch = "wasm32")))]
fn memory() -> Option<Arc<dyn Fn() -> usize + Send + Sync>> {
    None
}
