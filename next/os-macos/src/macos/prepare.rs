//! What the processes of the service do before anything else.

use keyrx_host::cli::Role;

/// Keeps them running, together and private. None of this is needed to work,
/// so what macOS does not allow is left out.
pub fn prepare(role: Role) {
    /// `PT_DENY_ATTACH`: no debugger can look into the keys.
    const DENY_ATTACH: i32 = 31;
    if role == Role::Reader {
        // It limits itself, see `keyrx_profile::apart`.
        return;
    }
    // SAFETY: plain calls about this process; ignoring a signal runs no code of
    // ours, and no other thread exists yet.
    unsafe {
        // Ctrl+Z would stop both processes, and a job in the background stops
        // when it writes to the terminal.
        for signal in [libc::SIGTSTP, libc::SIGTTIN, libc::SIGTTOU] {
            libc::signal(signal, libc::SIG_IGN);
        }
        let none = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        libc::setrlimit(libc::RLIMIT_CORE, &raw const none);
        if role == Role::Worker {
            // What a terminal sends goes to the watchdog, which ends both.
            libc::setsid();
            libc::ptrace(DENY_ATTACH, 0, std::ptr::null_mut(), 0);
        }
    }
}

/// This thread handles keys: somebody waits for each.
pub fn hurry() {
    // SAFETY: about this thread only.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0);
    }
}
