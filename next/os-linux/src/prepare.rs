//! What the processes of the service do before anything else.

use keyrx_host::cli::Role;
use nix::sys::mman::{mlockall, MlockAllFlags};
use nix::sys::prctl;
use nix::sys::resource::{getrlimit, setrlimit, Resource, RLIM_INFINITY};
use nix::sys::signal::{signal, SigHandler, Signal};
use nix::unistd::setsid;

/// Keeps them running, together and private. None of this is needed to work,
/// so what a system does not allow is left out.
pub fn prepare(role: Role) {
    if role == Role::Reader {
        // It limits itself, see `keyrx_profile::apart`.
        return;
    }
    ignore_the_terminal();
    if role == Role::Worker {
        // If the watchdog ends, this process ends at the same moment, even if
        // it is frozen, and the kernel gives the keyboards back.
        let _ = prctl::set_pdeathsig(Signal::SIGKILL);
        // What a terminal sends goes to the watchdog, which ends both in order.
        let _ = setsid();
    }
    // No memory image on disk after a crash, and no other program of this user
    // can look into them. The watchdog has no keys, but who can write into it
    // can tell it to leave the keyboards alone, or not to notice anything.
    let _ = prctl::set_dumpable(false);
    let _ = setrlimit(Resource::RLIMIT_CORE, 0, 0);
    // Never on the swap disk: neither the recording nor a page that the next
    // key, or the watchdog, needs. With a limit, later requests for memory
    // would fail.
    let limit = getrlimit(Resource::RLIMIT_MEMLOCK);
    if limit.is_ok_and(|(soft, _)| soft == RLIM_INFINITY) {
        let _ = mlockall(MlockAllFlags::MCL_CURRENT | MlockAllFlags::MCL_FUTURE);
    }
}

/// Ctrl+Z would stop both processes: the keyboard would be held for ever, with
/// nobody to notice, not even for the emergency keys. The same happens when a
/// job in the background reads from the terminal or writes to it.
#[allow(unsafe_code)]
fn ignore_the_terminal() {
    for which in [Signal::SIGTSTP, Signal::SIGTTIN, Signal::SIGTTOU] {
        // SAFETY: ignoring runs no code of ours in a signal handler, and no
        // other thread exists yet.
        let _ = unsafe { signal(which, SigHandler::SigIgn) };
    }
}
