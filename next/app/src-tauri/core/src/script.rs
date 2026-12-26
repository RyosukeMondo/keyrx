//! Scripts, run in a process of their own: a script can end the process that
//! runs it.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use keyrx_profile::{apart, Problem};
use keyrx_web::script::{list, shown};
use serde_json::Value;

use crate::Refusal;

/// The word that makes the program a child, see [`answer_if_child`].
const CHILD: &str = "read-profile";

/// Before anything else: whether this process only is the child that reads one
/// profile. It has printed its answer then and should end.
#[must_use]
pub fn answer_if_child(mut arguments: impl Iterator<Item = std::ffi::OsString>) -> bool {
    let (word, path) = (arguments.next(), arguments.next());
    let Some(path) = path.filter(|_| word.as_deref() == Some(OsStr::new(CHILD))) else {
        return false;
    };
    println!("{}", apart::answer(Path::new(&path)));
    true
}

/// What the screen shows of the script `path`. `program` is this program;
/// files are named as seen from `folder`.
///
/// # Errors
///
/// The mistakes in the script, each with its file and line.
pub fn read(program: &Path, folder: &Path, path: &Path) -> Result<Value, Refusal> {
    let mut child = Command::new(program);
    child.arg(CHILD).arg(path);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut loaded = apart::load_apart(&mut child, path).map_err(|problems| {
        let list = list(&problems);
        let problems = list.as_array().into_iter().flatten();
        Refusal {
            kind: "bad_profile".into(),
            message: format!("{name} has mistakes"),
            reason: None,
            problems: problems.map(|p| place(p, folder)).collect(),
        }
    })?;
    loaded
        .notes
        .iter_mut()
        .for_each(|n: &mut Problem| n.place.file = short(&n.place.file, folder));
    let mut shown = shown(&loaded, &name).map_err(Refusal::files)?;
    for place in shown["places"].as_array_mut().into_iter().flatten() {
        let file = short(place["file"].as_str().unwrap_or_default(), folder);
        place["file"] = file.into();
    }
    Ok(shown)
}

/// The same shape as the service gives its problems.
fn place(problem: &Value, folder: &Path) -> Value {
    let file = short(problem["file"].as_str().unwrap_or_default(), folder);
    serde_json::json!({
        "place": { "file": file, "line": problem["line"] },
        "message": problem["message"],
    })
}

fn short(file: &str, folder: &Path) -> String {
    let inside = Path::new(file).strip_prefix(folder);
    inside.map_or_else(|_| file.to_owned(), |f| f.display().to_string())
}

/// The file to open for a place that [`read`] named: another script that this
/// one loads, or else the profile itself.
#[must_use]
pub fn file_of(profile: PathBuf, folder: &Path, place: Option<&str>) -> PathBuf {
    let other = place.map(|file| folder.join(file));
    let script = |p: &PathBuf| keyrx_profile::Form::of(p) == Some(keyrx_profile::Form::Script);
    other
        .filter(|p| script(p) && script(&profile) && p.is_file())
        .unwrap_or(profile)
}
