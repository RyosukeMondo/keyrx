//! Who this is, in the words of Windows, and what only this user may open.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    GetAce, GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenLogonSid,
    TokenUser, LABEL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SYSTEM_MANDATORY_LABEL_ACE, TOKEN_GROUPS, TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::SystemServices::SECURITY_MANDATORY_MEDIUM_RID;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcessToken,
};

use super::{why, wide, Handle};

/// This user, this sign-in and this session.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Me {
    /// The user (`S-1-5-21-...`).
    pub user: String,
    /// The sign-in (`S-1-5-5-...`): every program that was started from this
    /// desktop has it, with or without the rights of an administrator, and
    /// nobody else.
    pub sign_in: String,
    pub session: u32,
}

/// # Errors
///
/// When Windows does not say. Then nothing can be protected.
pub fn me() -> std::io::Result<Me> {
    let mut buffer = [0u64; 64];
    // SAFETY: the buffer is as large as said and aligned for both structures,
    // whose pointers point into it.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(why());
        }
        let token = Handle::new(token)?;
        let mut ask = |what| {
            let size = u32::try_from(size_of_val(&buffer)).unwrap_or(0);
            let (into, mut needed) = (buffer.as_mut_ptr(), 0);
            let done = GetTokenInformation(token.raw(), what, into.cast(), size, &mut needed);
            (done != 0).then_some(into).ok_or_else(why)
        };
        let user = text((*ask(TokenUser)?.cast::<TOKEN_USER>()).User.Sid)?;
        let sign_in = text((*ask(TokenLogonSid)?.cast::<TOKEN_GROUPS>()).Groups[0].Sid)?;
        let mut session = 0;
        if ProcessIdToSessionId(GetCurrentProcessId(), &mut session) == 0 {
            return Err(why());
        }
        Ok(Me {
            user,
            sign_in,
            session,
        })
    }
}

/// # Safety
///
/// `sid` must point to a valid SID.
unsafe fn text(sid: PSID) -> std::io::Result<String> {
    // SAFETY: Windows gives a text with a zero at the end, which is given back.
    unsafe {
        let mut text = null_mut();
        if ConvertSidToStringSidW(sid, &mut text) == 0 {
            return Err(why());
        }
        let length = (0..).take_while(|at| *text.add(*at) != 0).count();
        let copy = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        LocalFree(text.cast());
        Ok(copy)
    }
}

/// Who may open something, made from its text form.
pub struct Rights(PSECURITY_DESCRIPTOR);

// SAFETY: memory that is only read, and freed once, by whoever has it last.
unsafe impl Send for Rights {}

impl Drop for Rights {
    fn drop(&mut self) {
        // SAFETY: Windows made it for us, and it is given back once.
        unsafe { LocalFree(self.0) };
    }
}

impl Rights {
    /// # Errors
    ///
    /// When Windows does not understand it.
    pub fn of(text: &str) -> std::io::Result<Self> {
        let text = wide(text);
        let mut made = null_mut();
        // SAFETY: the text ends with zero.
        let done = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION_1,
                &mut made,
                null_mut(),
            )
        };
        (done != 0).then_some(Self(made)).ok_or_else(why)
    }

    #[must_use]
    pub fn raw(&self) -> PSECURITY_DESCRIPTOR {
        self.0
    }
}

/// Who made the other end.
///
/// # Errors
///
/// When Windows does not say.
pub fn owner(of: &Handle) -> std::io::Result<String> {
    let (mut owner, mut all) = (null_mut(), null_mut());
    // SAFETY: `owner` points into `all`, which is given back after its use.
    unsafe {
        let error = GetSecurityInfo(
            of.raw(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut all,
        );
        if error != 0 {
            return Err(std::io::Error::from_raw_os_error(error.cast_signed()));
        }
        let text = text(owner);
        LocalFree(all);
        text
    }
}

/// The trust of an ordinary program (medium integrity).
pub const ORDINARY: u32 = SECURITY_MANDATORY_MEDIUM_RID.cast_unsigned();

/// The trust that the maker of the other end had at most: Windows lets no
/// program give a thing more than its own.
///
/// # Errors
///
/// When Windows does not say.
pub fn trust(of: &Handle) -> std::io::Result<u32> {
    let (mut list, mut all) = (null_mut(), null_mut());
    // SAFETY: `list` points into `all`, which is given back after its use. The
    // first and only entry of such a list is a label.
    unsafe {
        let error = GetSecurityInfo(
            of.raw(),
            SE_KERNEL_OBJECT,
            LABEL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut list,
            &mut all,
        );
        if error != 0 {
            return Err(std::io::Error::from_raw_os_error(error.cast_signed()));
        }
        let mut entry = null_mut();
        // Windows puts a label on whatever a program of low trust makes; a
        // thing without one is ordinary.
        let trust = if list.is_null() || GetAce(list, 0, &mut entry) == 0 {
            ORDINARY
        } else {
            let entry = entry.cast::<SYSTEM_MANDATORY_LABEL_ACE>();
            let sid = (&raw const (*entry).SidStart).cast_mut().cast();
            let parts = u32::from(*GetSidSubAuthorityCount(sid));
            *GetSidSubAuthority(sid, parts.saturating_sub(1))
        };
        LocalFree(all);
        Ok(trust)
    }
}

/// An attribute structure for `rights`, which has to live longer.
#[must_use]
pub fn attributes(rights: &Rights) -> windows_sys::Win32::Security::SECURITY_ATTRIBUTES {
    windows_sys::Win32::Security::SECURITY_ATTRIBUTES {
        nLength: size_of::<windows_sys::Win32::Security::SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: rights.raw(),
        bInheritHandle: 0,
    }
}
