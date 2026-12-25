//! Which program is at the other end of a connection.

use std::os::unix::net::UnixStream;

/// For the eyes of the user: the file of the program and its process id.
///
/// The kernel says it, not the program. Still it proves little: a script is
/// only seen as its interpreter, and a program can start another one that keeps
/// the connection.
pub fn program_of(stream: &UnixStream) -> String {
    let Some(pid) = pid(stream) else {
        return "(unknown)".into();
    };
    let file = std::fs::read_link(format!("/proc/{pid}/exe"));
    let file = file.map(|f| f.to_string_lossy().into_owned());
    named(file.ok().as_deref(), pid)
}

fn named(file: Option<&str>, pid: i32) -> String {
    let file = file.unwrap_or("(unknown)");
    // The end says more. A desktop may read "<" as the begin of a tag.
    let skip = file.chars().count().saturating_sub(LONGEST);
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

#[cfg(not(target_os = "linux"))]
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
        let me = std::env::current_exe().unwrap();
        let me = me.file_name().unwrap().to_str().unwrap().to_owned();
        let said = program_of(&one);
        assert!(said.contains(&me), "{said}");
        assert!(said.ends_with(&format!("({})", std::process::id())));
    }

    #[test]
    fn a_name_cannot_break_the_message() {
        assert_eq!(named(Some("/a/<b>\n&c"), 7), "/a/?b???c (7)");
        assert_eq!(named(None, 7), "(unknown) (7)");
        let long = named(Some(&"x".repeat(500)), 7);
        assert!(long.starts_with('…') && long.chars().count() < 90);
    }
}
