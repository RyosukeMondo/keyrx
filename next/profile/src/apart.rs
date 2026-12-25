//! Loading a script in a process of its own.
//!
//! The limits of a script are counted between its steps. What the script
//! language does inside one step cannot be stopped from within, and a program
//! that runs out of stack or memory ends at once. A program that must not end,
//! such as the one that holds the keyboard, starts itself again as a child:
//!
//! ```text
//! parent: load_apart(Command::new(itself).arg("read-profile").arg(path), path)
//! child:  print!("{}", answer(path))
//! ```
//!
//! The rules travel as the text of a settings file, so a new kind of rule needs
//! nothing here. The parent gets a keymap with the same meaning, not always
//! with the same order of rules and layers; its places fit to it.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use keyrx_engine::{Keymap, RuleId};
use keyrx_script::{Place, Places, Problem};
use serde_json::{json, Value};

use crate::copy::{same_rule, text};
use crate::{Form, Loaded};

/// The word that makes a program the child, see [`answer_if_asked`].
pub const READER: &str = "read-profile";
/// Address space of the child: the stack of a script, and room for the rest.
#[cfg(unix)]
const SPACE_BYTES: u64 = 1024 * 1024 * 1024;
/// How long the parent waits: longer than a script may run.
const PATIENCE: Duration = Duration::from_secs(20);
/// Bytes of an answer, far more than the largest profile needs.
const MOST_ANSWER: u64 = 16 * 1024 * 1024;

/// Loads `path`, a script in a process apart. For programs that begin with
/// [`answer_if_asked`].
///
/// # Errors
///
/// Like [`load_apart`].
pub fn load(path: &Path) -> Result<Loaded, Vec<Problem>> {
    if Form::of(path) != Some(Form::Script) {
        return crate::load(path);
    }
    let program = std::env::current_exe().map_err(|e| {
        vec![about(
            path,
            format!("this program cannot be started again: {e}"),
        )]
    })?;
    load_apart(Command::new(program).arg(READER).arg(path), path)
}

/// The first thing a program does that uses [`load`]: whether this process only
/// is the child. It has printed its answer then and has to end.
#[must_use]
pub fn answer_if_asked() -> bool {
    let mut arguments = std::env::args_os().skip(1);
    let asked = arguments.next().is_some_and(|word| word == READER);
    let Some(path) = arguments.next().filter(|_| asked) else {
        return false;
    };
    println!("{}", answer(Path::new(&path)));
    true
}

/// The child's part: loads `path` with less memory for this process, which
/// should do nothing else, and gives the text to print to standard output.
#[must_use]
pub fn answer(path: &Path) -> String {
    limit_this_process();
    let answer = crate::load(path).and_then(|loaded| {
        encode(&loaded).map_err(|e| vec![about(path, format!("the result cannot be written: {e}"))])
    });
    let value = answer.unwrap_or_else(|problems| {
        let problems: Vec<Value> = problems.iter().map(problem_value).collect();
        json!({ "problems": problems })
    });
    value.to_string()
}

#[cfg(unix)]
fn limit_this_process() {
    use rustix::process::{getrlimit, setrlimit, Resource, Rlimit};
    let most = getrlimit(Resource::As).maximum;
    let limit = Rlimit {
        current: Some(most.map_or(SPACE_BYTES, |most| most.min(SPACE_BYTES))),
        maximum: most,
    };
    // Without it the limits inside the script still hold.
    let _ = setrlimit(Resource::As, limit);
}

#[cfg(not(unix))]
fn limit_this_process() {}

/// The parent's part: `command` must print the [`answer`] for `path`.
///
/// # Errors
///
/// The problems of the profile, or that the child did not answer.
pub fn load_apart(command: &mut Command, path: &Path) -> Result<Loaded, Vec<Problem>> {
    let failed = |message: &str| vec![about(path, message.to_owned())];
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            failed(&format!(
                "the profile cannot be read in another process: {e}"
            ))
        })?;
    let output = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let read = output.map(|o| o.take(MOST_ANSWER).read_to_string(&mut text));
        read.is_some_and(|r| r.is_ok()).then_some(text)
    });
    let in_time = wait(&mut child);
    let text = reader.join().ok().flatten();
    if !in_time {
        return Err(failed("the script took too long and was stopped"));
    }
    let value = text.and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let Some(value) = value else {
        let text = "the script needed more memory than allowed and was stopped";
        return Err(failed(text));
    };
    if let Some(problems) = value.get("problems").and_then(Value::as_array) {
        return Err(problems.iter().map(problem_of).collect());
    }
    decode(&value).ok_or_else(|| failed("the other process gave an answer that makes no sense"))
}

/// Whether `child` ended in time; it has ended in any case afterwards.
fn wait(child: &mut Child) -> bool {
    let start = Instant::now();
    while start.elapsed() < PATIENCE {
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

fn about(path: &Path, message: String) -> Problem {
    let file = path.display().to_string();
    Problem {
        place: Place { file, line: 0 },
        message,
    }
}

fn problem_value(problem: &Problem) -> Value {
    json!([problem.place.file, problem.place.line, problem.message])
}

fn problem_of(value: &Value) -> Problem {
    Problem {
        place: Place {
            file: string(value.get(0)),
            line: number(value.get(1)),
        },
        message: string(value.get(2)),
    }
}

fn string(value: Option<&Value>) -> String {
    let text = value.and_then(Value::as_str);
    text.unwrap_or_default().to_owned()
}

fn number(value: Option<&Value>) -> u32 {
    let number = value.and_then(Value::as_u64);
    number.and_then(|n| u32::try_from(n).ok()).unwrap_or(0)
}

/// The rules as text, and the place of each in the order they have there.
fn encode(loaded: &Loaded) -> Result<Value, String> {
    let text = text(&loaded.keymap).map_err(|e| e.to_string())?;
    let copy = keyrx_config::parse(&text).map_err(|_| "a rule has no other form")?;
    let places = places_for(&copy, &loaded.keymap, &loaded.places);
    let places = places.ok_or("a rule got lost")?;
    let notes: Vec<Value> = loaded.notes.iter().map(problem_value).collect();
    Ok(json!({
        "script": loaded.form == Form::Script,
        "text": text,
        "files": loaded.places.files(),
        "places": places,
        "notes": notes,
    }))
}

/// `[file number, line]` for every rule of every block of `copy`.
fn places_for(copy: &Keymap, keymap: &Keymap, places: &Places) -> Option<Vec<Vec<[usize; 2]>>> {
    let blocks = copy.blocks.iter().zip(&keymap.blocks).enumerate();
    let block = |(at, (copied, block)): (usize, (&keyrx_engine::Block, &keyrx_engine::Block))| {
        let place = |rule| {
            let mut all = (0..).map(RuleId).zip(block.rules());
            let (id, _) = all.find(|(_, r)| same_rule((copy, rule), (keymap, r)))?;
            let place = places.of(at, id)?;
            // Of no known file: a number that none has.
            let files = places.files();
            let file = files.iter().position(|f| *f == place.file);
            let file = file.unwrap_or(files.len());
            Some([file, place.line as usize])
        };
        copied.rules().iter().map(place).collect::<Option<Vec<_>>>()
    };
    blocks.map(block).collect()
}

fn decode(value: &Value) -> Option<Loaded> {
    let text = value.get("text")?.as_str()?;
    let keymap = keyrx_config::parse(text).ok()?;
    let list = |name: &str| value.get(name)?.as_array();
    let files = list("files")?.iter().map(|f| string(Some(f))).collect();
    let place = |v: &Value| {
        let file = u16::try_from(v.get(0)?.as_u64()?).ok()?;
        Some((file, number(v.get(1))))
    };
    let block = |v: &Value| v.as_array()?.iter().map(place).collect::<Option<Vec<_>>>();
    let rules: Vec<Vec<_>> = list("places")?.iter().map(block).collect::<Option<_>>()?;
    let form = if value.get("script")?.as_bool()? {
        Form::Script
    } else {
        Form::Settings
    };
    let keymap = with_lines(keymap, &rules);
    Some(Loaded {
        keymap,
        form,
        notes: list("notes")?.iter().map(problem_of).collect(),
        places: Places::new(files, rules),
    })
}

/// `keymap` with the lines of `places` instead of its own.
fn with_lines(keymap: Keymap, places: &[Vec<(u16, u32)>]) -> Keymap {
    let mut all = places.iter();
    let blocks = keymap.blocks.into_iter().map(|block| {
        let mut lines = all.next().into_iter().flatten().map(|(_, line)| *line);
        crate::copy::with_lines(&block, || lines.next().unwrap_or(0))
    });
    Keymap {
        blocks: blocks.collect(),
        layers: keymap.layers,
    }
}
