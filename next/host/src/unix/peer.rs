//! Which program is at the other end of a connection.

use std::os::unix::net::UnixStream;

/// What a system knows about its processes, by their numbers.
pub trait Processes {
    /// The file of the program.
    fn file_of(&self, pid: i32) -> Option<String>;

    /// Who started it; `None` if that one is gone.
    fn parent(&self, pid: i32) -> Option<i32>;
}

/// The folder `/proc`. macOS has none: its backend brings its own
/// [`Processes`], and without it only the number is said.
pub struct Proc;

impl Processes for Proc {
    fn file_of(&self, pid: i32) -> Option<String> {
        let file = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
        Some(file.to_string_lossy().into_owned())
    }

    fn parent(&self, pid: i32) -> Option<i32> {
        let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // The name before it can have spaces and brackets.
        let (_, rest) = text.rsplit_once(')')?;
        let parent = rest.split_whitespace().nth(1)?.parse().ok()?;
        // 1 takes over whoever lost its parent.
        (parent > 1).then_some(parent)
    }
}

/// How many programs are named that started one another.
const PARENTS: usize = 3;

/// For the eyes of the user: the file of the program and its process id.
///
/// The kernel says it, not the program. Still it proves little: a script is
/// only seen as its interpreter, and a program can start another one that keeps
/// the connection. If that is keyrx itself (`keyrx record --json`), whoever
/// started it is named, too, or anybody could ask in the name of keyrx.
pub fn program_of(stream: &UnixStream, all: &dyn Processes) -> String {
    pid(stream).map_or_else(|| "(unknown)".into(), |pid| program(all, pid))
}

fn program(all: &dyn Processes, pid: i32) -> String {
    let file = all.file_of(pid);
    let mut said = named(file.as_deref(), pid, LONGEST);
    if file.as_deref().is_none_or(is_keyrx) {
        said += &started_by(all, pid);
    }
    said
}

/// This one, or another copy that calls itself the same.
fn is_keyrx(file: &str) -> bool {
    let me = std::env::current_exe().unwrap_or_default();
    // An update took its file away.
    let file = file.trim_end_matches(" (deleted)");
    file == me.to_string_lossy() || file.rsplit('/').next() == Some("keyrx")
}

fn started_by(all: &dyn Processes, pid: i32) -> String {
    let parents = std::iter::successors(all.parent(pid), |pid| all.parent(*pid));
    let name = |pid| {
        let name = named(all.file_of(pid).as_deref(), pid, LONGEST / 2);
        format!(", started by {name}")
    };
    let said: String = parents.take(PARENTS).map(name).collect();
    if said.is_empty() {
        return ", started by a program that is gone".into();
    }
    said
}

fn named(file: Option<&str>, pid: i32, longest: usize) -> String {
    let file = file.unwrap_or("(unknown)");
    // The end says more. A desktop may read "<" as the begin of a tag.
    let skip = file.chars().count().saturating_sub(longest);
    let harmless = |c: char| {
        if c.is_control() || "<>&".contains(c) {
            '?'
        } else {
            c
        }
    };
    let file: String = file.chars().skip(skip).map(harmless).collect();
    let cut = if skip > 0 { "…" } else { "" };
    format!("{cut}{file} ({pid})")
}

const LONGEST: usize = 80;

#[cfg(target_os = "linux")]
fn pid(stream: &UnixStream) -> Option<i32> {
    use nix::sys::socket::{getsockopt, sockopt::PeerCredentials};
    Some(getsockopt(stream, PeerCredentials).ok()?.pid())
}

#[cfg(target_os = "macos")]
fn pid(stream: &UnixStream) -> Option<i32> {
    use nix::sys::socket::{getsockopt, sockopt::LocalPeerPid};
    getsockopt(stream, LocalPeerPid).ok()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn pid(_: &UnixStream) -> Option<i32> {
    None
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    #[cfg(target_os = "linux")]
    fn this_program_is_known_by_its_file() {
        let (one, _other) = UnixStream::pair().unwrap();
        let said = program_of(&one, &Proc);
        let me = std::env::current_exe().unwrap();
        let me = me.file_name().unwrap().to_str().unwrap().to_owned();
        assert!(said.contains(&me), "{said}");
        assert!(said.contains(&format!("({})", std::process::id())));
        // It is the program under test, as `keyrx record` is.
        assert!(said.contains("), started by /"), "{said}");
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn another_program_is_named_alone_and_keyrx_with_its_parents() {
        let mut child = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let pid = child.id().cast_signed();
        // Until then it is a copy of this process.
        while Proc.file_of(pid).as_deref().is_none_or(is_keyrx) {
            std::thread::yield_now();
        }
        let (said, by) = (program(&Proc, pid), started_by(&Proc, pid));
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!said.contains("started by"), "{said}");
        let me = format!("({})", std::process::id());
        assert!(by.starts_with(", started by ") && by.contains(&me), "{by}");
        assert_eq!(by.matches("started by").count(), PARENTS);
        assert_eq!(
            started_by(&Proc, pid),
            ", started by a program that is gone"
        );
        assert!(is_keyrx("/opt/x/keyrx (deleted)") && !is_keyrx("/usr/bin/python3"));
    }

    #[test]
    fn a_name_cannot_break_the_message() {
        assert_eq!(named(Some("/a/<b>\n&c"), 7, 80), "/a/?b???c (7)");
        assert_eq!(named(None, 7, 80), "(unknown) (7)");
        let long = named(Some(&"x".repeat(500)), 7, 80);
        assert!(long.starts_with('…') && long.chars().count() < 90);
    }
}
