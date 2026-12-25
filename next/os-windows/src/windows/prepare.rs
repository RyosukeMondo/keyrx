//! What the processes of the service do before anything else.

use std::ptr::null;

use keyrx_host::cli::Role;
use windows_sys::Win32::System::Console::{GetStdHandle, STD_OUTPUT_HANDLE};
use windows_sys::Win32::System::Diagnostics::Debug::{
    SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
    JOB_OBJECT_LIMIT_PROCESS_MEMORY,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, SetPriorityClass, SetProcessShutdownParameters, ABOVE_NORMAL_PRIORITY_CLASS,
    IDLE_PRIORITY_CLASS,
};

use super::memory::hand_down;

/// Like the address space of a reader on Linux.
const READER_BYTES: usize = 1024 * 1024 * 1024;

/// Nothing of this is needed to work, so what Windows refuses is left out.
pub fn prepare(role: Role) {
    // A crash ends the process at once: no question in a window, no report with
    // a copy of the memory, while the keys of the computer wait.
    // SAFETY: plain calls about this process.
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
        let this = GetCurrentProcess();
        match role {
            // Signing out ends programs with a higher number first, and the
            // usual one is 0x280: the worker releases its keys, then this one
            // hears that it ended well.
            Role::Watchdog => {
                SetProcessShutdownParameters(0x180, 0);
                SetPriorityClass(this, ABOVE_NORMAL_PRIORITY_CLASS);
            }
            Role::Worker => {
                SetPriorityClass(this, ABOVE_NORMAL_PRIORITY_CLASS);
                // Else a process that reads a profile would keep the pipe open,
                // and the watchdog would not see at once that this one is gone.
                let _ = hand_down(GetStdHandle(STD_OUTPUT_HANDLE), false);
            }
            Role::Reader => {
                SetPriorityClass(this, IDLE_PRIORITY_CLASS);
                limit_this_process();
            }
        }
    }
}

/// A script can take all memory. It also cannot start another process.
fn limit_this_process() {
    // SAFETY: the structure is as large as said. The job is never closed; it
    // goes with this process.
    unsafe {
        let job = CreateJobObjectW(null(), null());
        if job.is_null() {
            return;
        }
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_PROCESS_MEMORY | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
        limits.ProcessMemoryLimit = READER_BYTES;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        AssignProcessToJobObject(job, GetCurrentProcess());
    }
}
