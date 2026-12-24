//! What the process that handles keys does before anything else.

use nix::sys::mman::{mlockall, MlockAllFlags};
use nix::sys::prctl;
use nix::sys::resource::{getrlimit, setrlimit, Resource, RLIM_INFINITY};
use nix::sys::signal::Signal;

/// Ties it to its watchdog and keeps what is typed out of files. None of this
/// is needed to work, so what a system does not allow is left out.
pub fn prepare() {
    // If the watchdog ends, this process ends at the same moment, even if it
    // is frozen, and the kernel gives the keyboards back.
    let _ = prctl::set_pdeathsig(Signal::SIGKILL);
    // No memory image on disk after a crash, and no other program of this user
    // can look into this one.
    let _ = prctl::set_dumpable(false);
    let _ = setrlimit(Resource::RLIMIT_CORE, 0, 0);
    // Never on the swap disk: neither the recording nor a page that the next
    // key needs. With a limit, later requests for memory would fail.
    let limit = getrlimit(Resource::RLIMIT_MEMLOCK);
    if limit.is_ok_and(|(soft, _)| soft == RLIM_INFINITY) {
        let _ = mlockall(MlockAllFlags::MCL_CURRENT | MlockAllFlags::MCL_FUTURE);
    }
}
