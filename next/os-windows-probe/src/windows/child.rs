//! Starts this program once more as the measuring process and holds it so that
//! it cannot outlive the window.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{
    CloseHandle, DuplicateHandle, GetLastError, DUPLICATE_SAME_ACCESS, HANDLE,
    INVALID_HANDLE_VALUE, WAIT_TIMEOUT,
};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, MapViewOfFile, FILE_MAP_ALL_ACCESS, PAGE_READWRITE,
};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, GetCurrentProcess, GetExitCodeProcess, ResumeThread, TerminateProcess,
    WaitForSingleObject, CREATE_SUSPENDED, PROCESS_INFORMATION, STARTF_FORCEOFFFEEDBACK,
    STARTUPINFOW,
};

use super::{fault, now, wide};
use crate::board::Board;
use crate::guide::HARD_LIMIT;

/// First argument of the measuring process.
pub const MEASURE: &str = "--measure";

/// Closes the handle when it goes.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: a handle of this process, closed once.
        unsafe { CloseHandle(self.0) };
    }
}

impl Handle {
    /// # Errors
    /// The number Windows gave instead of a handle.
    fn new(handle: HANDLE) -> Result<Self, u32> {
        // SAFETY: only asks for a number.
        (!handle.is_null())
            .then_some(Self(handle))
            .ok_or_else(|| unsafe { GetLastError() })
    }
}

pub struct Child {
    pub board: &'static Board,
    process: Option<Handle>,
    /// Windows ends all processes of the job when this handle is closed, and
    /// it closes it when this process ends, however it ends.
    job: Option<Handle>,
}

impl Child {
    /// # Errors
    /// The number Windows gave as the reason.
    pub fn start() -> Result<Self, u32> {
        let inherit = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: null_mut(),
            bInheritHandle: 1,
        };
        let size = size_of::<Board>();
        // SAFETY: memory without a name, so only a process that inherits the
        // handle can see it. Windows fills it with zeros, a valid board. The
        // view is never closed: one board per check, at most a few pages.
        let (memory, board) = unsafe {
            let memory = Handle::new(CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                &inherit,
                PAGE_READWRITE,
                0,
                size as u32,
                std::ptr::null(),
            ))?;
            let view = MapViewOfFile(memory.0, FILE_MAP_ALL_ACCESS, 0, 0, size);
            let board = view.Value.cast::<Board>().as_ref();
            (memory, board.ok_or_else(|| GetLastError())?)
        };
        if fault::asked("one-process") {
            // The shape of the first version, for the trial.
            std::thread::spawn(|| super::measure::run(board));
            return Ok(Self {
                board,
                process: None,
                job: None,
            });
        }
        let job = job()?;
        let process = start(&memory, &job)?;
        Ok(Self {
            board,
            process: Some(process),
            job: Some(job),
        })
    }

    /// The code the measuring process ended with, if it ended.
    pub fn ended(&self) -> Option<u32> {
        let process = self.process.as_ref()?;
        let mut code = 0;
        // SAFETY: a handle this process holds.
        unsafe {
            if WaitForSingleObject(process.0, 0) == WAIT_TIMEOUT {
                return None;
            }
            GetExitCodeProcess(process.0, &mut code);
        }
        Some(code)
    }

    /// When this returns, nothing looks at keys any more.
    pub fn end(self) {
        self.board.end();
        let (Some(process), Some(job)) = (&self.process, &self.job) else {
            return;
        };
        // SAFETY: handles this process holds.
        unsafe {
            if WaitForSingleObject(process.0, 1_500) == WAIT_TIMEOUT {
                TerminateJobObject(job.0, 1);
                WaitForSingleObject(process.0, 1_000);
            }
        }
    }
}

fn job() -> Result<Handle, u32> {
    // SAFETY: the structure is as large as said and lives until the call returns.
    unsafe {
        let job = Handle::new(CreateJobObjectW(std::ptr::null(), std::ptr::null()))?;
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        // It cannot start another process.
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
        let done = SetInformationJobObject(
            job.0,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        if done == 0 {
            return Err(GetLastError());
        }
        Ok(job)
    }
}

/// Starts this very file, asleep until the job holds it.
fn start(memory: &Handle, job: &Handle) -> Result<Handle, u32> {
    const FILE_NOT_FOUND: u32 = 2;
    let program = std::env::current_exe().map_err(|_| FILE_NOT_FOUND)?;
    let program = program.to_str().ok_or(FILE_NOT_FOUND)?;
    // SAFETY: all structures and texts live until the calls return; every
    // handle is closed once, by `Handle`.
    unsafe {
        let this = GetCurrentProcess();
        let mut inherited = null_mut();
        let same = DUPLICATE_SAME_ACCESS;
        if DuplicateHandle(this, this, this, &mut inherited, 0, 1, same) == 0 {
            return Err(GetLastError());
        }
        let window = Handle(inherited);
        let left = HARD_LIMIT.saturating_sub(now());
        let mut line = wide(&format!(
            "\"{program}\" {MEASURE} {} {} {left}",
            memory.0 as usize, window.0 as usize
        ));
        let mut how: STARTUPINFOW = std::mem::zeroed();
        how.cb = size_of::<STARTUPINFOW>() as u32;
        how.dwFlags = STARTF_FORCEOFFFEEDBACK;
        let mut made: PROCESS_INFORMATION = std::mem::zeroed();
        let done = CreateProcessW(
            wide(program).as_ptr(),
            line.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
            CREATE_SUSPENDED,
            std::ptr::null(),
            std::ptr::null(),
            &how,
            &mut made,
        );
        if done == 0 {
            return Err(GetLastError());
        }
        let (process, thread) = (Handle(made.hProcess), Handle(made.hThread));
        if AssignProcessToJobObject(job.0, process.0) == 0 {
            let why = GetLastError();
            TerminateProcess(process.0, why);
            return Err(why);
        }
        ResumeThread(thread.0);
        Ok(process)
    }
}
