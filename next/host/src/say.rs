//! Messages to standard error, which systemd writes to its journal. They never
//! contain keys.

use std::io::Write;

/// Never waits and never fails: the terminal can be gone, or be stopped with
/// Ctrl+S, and whoever says something here also watches over the keyboards.
#[cfg(unix)]
pub(crate) fn say(message: &str) {
    if can_write() {
        let _ = writeln!(std::io::stderr(), "keyrx: {message}");
    }
}

/// Whoever selects text in a console window of Windows stops every program that
/// writes to it, and nobody can ask before. So another thread writes, and it
/// gets a moment, not more.
#[cfg(not(unix))]
pub(crate) fn say(message: &str) {
    let line = format!("keyrx: {message}\n");
    let (done, is_done) = std::sync::mpsc::channel();
    let writer = std::thread::Builder::new().spawn(move || {
        let _ = std::io::stderr().write_all(line.as_bytes());
        let _ = done.send(());
    });
    if writer.is_ok() {
        let _ = is_done.recv_timeout(std::time::Duration::from_millis(100));
    }
}

#[cfg(unix)]
fn can_write() -> bool {
    use nix::poll::{poll, PollFd, PollFlags, PollTimeout};
    use std::os::fd::AsFd;
    let error = std::io::stderr();
    let mut fds = [PollFd::new(error.as_fd(), PollFlags::POLLOUT)];
    let ready = |fd: &PollFd| {
        fd.revents()
            .is_some_and(|r| r.contains(PollFlags::POLLOUT) && !r.contains(PollFlags::POLLERR))
    };
    poll(&mut fds, PollTimeout::ZERO).is_ok() && fds.iter().all(ready)
}
