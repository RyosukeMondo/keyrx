//! The start at sign-in: one value in the registry of this user. It shows in
//! the Task Manager under "Startup apps", where the user can switch it off, too.

use std::path::Path;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
    RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
};

use super::wide;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Here the Task Manager keeps what the user switched off; the value in [`KEY`]
/// stays then.
const SWITCHED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "keyrx";
/// The sign in the tray, which starts the service; and the service without a
/// window for its text, where there is no sign. They lie beside this one.
const PROGRAMS: [(&str, &str); 2] = [
    ("keyrx-tray.exe", "--at-sign-in"),
    ("keyrx-background.exe", "run --all-keyboards"),
];

/// Whether keyrx starts at sign-in; with `on` it changes that first.
///
/// # Errors
///
/// When Windows refuses, or the program for it is missing.
pub fn at_sign_in(on: Option<bool>) -> Result<bool, String> {
    let (key, name) = (wide(KEY), wide(NAME));
    let failed = |what: &str, error| {
        let why = std::io::Error::from_raw_os_error(u32::cast_signed(error));
        format!("the start at sign-in cannot be {what}: {why}")
    };
    match on {
        Some(true) => {
            forget_the_switch();
            let line = wide(&command()?);
            let size = u32::try_from(size_of_val(&line[..])).unwrap_or(0);
            let (user, text) = (HKEY_CURRENT_USER, line.as_ptr().cast());
            // SAFETY: all texts end with zero and live until the call returns.
            let error =
                unsafe { RegSetKeyValueW(user, key.as_ptr(), name.as_ptr(), REG_SZ, text, size) };
            (error == ERROR_SUCCESS)
                .then_some(true)
                .ok_or_else(|| failed("set", error))
        }
        Some(false) => {
            forget_the_switch();
            // SAFETY: as above.
            let error =
                unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
            [ERROR_SUCCESS, ERROR_FILE_NOT_FOUND]
                .contains(&error)
                .then_some(false)
                .ok_or_else(|| failed("removed", error))
        }
        None => {
            // SAFETY: only asks whether there is such a value.
            let error = unsafe {
                let user = HKEY_CURRENT_USER;
                let (kind, data, size) = (null_mut(), null_mut(), null_mut());
                let only = RRF_RT_REG_SZ;
                RegGetValueW(user, key.as_ptr(), name.as_ptr(), only, kind, data, size)
            };
            match error {
                ERROR_SUCCESS => Ok(!is_switched_off()),
                ERROR_FILE_NOT_FOUND => Ok(false),
                error => Err(failed("read", error)),
            }
        }
    }
}

/// Only our own value: the user says now what they want.
fn forget_the_switch() {
    let (key, name) = (wide(SWITCHED), wide(NAME));
    // SAFETY: the texts end with zero and live until the call returns.
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
}

/// The first byte is odd then. Not documented, but the same since Windows 8.
fn is_switched_off() -> bool {
    let (key, name) = (wide(SWITCHED), wide(NAME));
    let mut bytes = [0u8; 64];
    let mut size = bytes.len() as u32;
    // SAFETY: the buffer is as large as said; the texts end with zero.
    let error = unsafe {
        let (user, into) = (HKEY_CURRENT_USER, bytes.as_mut_ptr().cast());
        let (kind, only) = (null_mut(), RRF_RT_REG_BINARY);
        RegGetValueW(
            user,
            key.as_ptr(),
            name.as_ptr(),
            only,
            kind,
            into,
            &mut size,
        )
    };
    error == ERROR_SUCCESS && bytes[0] % 2 == 1
}

fn command() -> Result<String, String> {
    let this = std::env::current_exe().map_err(|e| e.to_string())?;
    let folder = this.parent().unwrap_or(Path::new(""));
    let there = PROGRAMS
        .iter()
        .find(|(name, _)| folder.join(name).is_file());
    let Some((name, arguments)) = there else {
        return Err(format!("no program for it is in {}", folder.display()));
    };
    let program = folder.join(name);
    Ok(format!("\"{}\" {arguments}", program.display()))
}
