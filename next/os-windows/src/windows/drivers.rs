//! What the drivers that mark keys say, asked of Windows. Only reads: nothing
//! is opened for writing, set or switched.

use std::ptr::{null, null_mut};
use std::sync::mpsc::{channel, sync_channel, Sender};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use keyrx_host::os::{OsError, Waker};
use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_Device_ID_ListW, CM_Get_Device_ID_List_SizeW,
    CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_List_SizeW,
    CM_Get_Device_Interface_PropertyW, CM_Get_Parent, CM_Locate_DevNodeW,
    CM_GETIDLIST_FILTER_CLASS, CM_GETIDLIST_FILTER_PRESENT, CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
    CM_LOCATE_DEVNODE_NORMAL, CR_BUFFER_SMALL, CR_SUCCESS,
};
use windows_sys::Win32::Devices::Properties::{
    DEVPKEY_Device_BusReportedDeviceDesc, DEVPKEY_Device_HardwareIds, DEVPKEY_Device_InstanceId,
    DEVPROPKEY, DEVPROP_TYPE_STRING, DEVPROP_TYPE_STRING_LIST, DEVPROP_TYPE_UINT32,
};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;

use super::{last_error, why, wide, Handle};
use crate::drivers::{keep_asking, look, same_device, Drivers, Patience, Plugged, Seen, Theirs};
use crate::front::Front;
use crate::marks::theirs::ANSWER;

/// The device to ask kbdaddid at, and the only question keyrx ever has.
const THEIR_DEVICE: &str = r"\\.\KbdAddIdControl";
const THEIR_LIST: u32 = 0x8010_2000;

/// `next/windows-driver/keyrx_public.h`.
const OUR_KEYBOARDS: GUID = GUID::from_u128(0x5d1c6a3e_0c0f_4d0c_9b0e_5f3f7f6b2a41);
const OUR_NUMBER: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0xb2f0e6a7_3c58_4f7e_8a55_1d9f0c7e6b13),
    pid: 2,
};

/// The class of keyboards, as Windows names it.
const KEYBOARDS: &str = "{4d36e96b-e325-11ce-bfc1-08002be10318}";

/// The start does not wait longer for a driver than this.
const FIRST: Duration = Duration::from_secs(1);

/// Tells the asking thread that keyboards came or went.
static NEWS: OnceLock<Sender<()>> = OnceLock::new();

pub struct Real;

impl Drivers for Real {
    fn theirs(&self) -> Theirs {
        super::fault::at("drivers");
        let name = wide(THEIR_DEVICE);
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
        // SAFETY: the name lives until the call returns. No right is asked for:
        // the question needs none.
        let device = unsafe {
            let none = null_mut();
            CreateFileW(name.as_ptr(), 0, share, null(), OPEN_EXISTING, 0, none)
        };
        let device = match Handle::new(device) {
            Ok(device) => device,
            Err(_) if matches!(last_error(), ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => {
                return Theirs::NotThere;
            }
            Err(e) => return Theirs::Refused(e.to_string()),
        };
        let mut answer = vec![0u8; ANSWER];
        let room = u32::try_from(answer.len()).unwrap_or(0);
        let mut got = 0;
        // SAFETY: the buffer has the given size and lives until the call
        // returns; the handle is not for overlapped use.
        let asked = unsafe {
            let to = answer.as_mut_ptr().cast();
            let none = null_mut();
            DeviceIoControl(
                device.raw(),
                THEIR_LIST,
                null(),
                0,
                to,
                room,
                &mut got,
                none,
            )
        };
        if asked == 0 {
            return Theirs::Refused(why().to_string());
        }
        answer.truncate(got as usize);
        Theirs::Answer(answer)
    }

    fn ours(&self) -> Vec<(u32, String)> {
        let only = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
        // SAFETY: the sizes and buffers are those of `list`.
        let interfaces = list(
            |size| unsafe {
                CM_Get_Device_Interface_List_SizeW(size, &OUR_KEYBOARDS, null(), only)
            },
            |to, room| unsafe {
                CM_Get_Device_Interface_ListW(&OUR_KEYBOARDS, null(), to, room, only)
            },
        );
        let one = |interface: String| {
            let name = wide(&interface);
            let get = |key: &DEVPROPKEY, wanted| {
                property(wanted, |kind, to, size| {
                    // SAFETY: the pointers are those of `property`.
                    unsafe {
                        CM_Get_Device_Interface_PropertyW(name.as_ptr(), key, kind, to, size, 0)
                    }
                })
            };
            let number = get(&OUR_NUMBER, DEVPROP_TYPE_UINT32);
            let number = number.and_then(|bytes| bytes.try_into().ok());
            let path = get(&DEVPKEY_Device_InstanceId, DEVPROP_TYPE_STRING)?;
            Some((number.map_or(0, u32::from_le_bytes), text(&path)?))
        };
        interfaces.into_iter().filter_map(one).collect()
    }

    fn plugged(&self) -> Vec<Plugged> {
        let class = wide(KEYBOARDS);
        let only = CM_GETIDLIST_FILTER_CLASS | CM_GETIDLIST_FILTER_PRESENT;
        // SAFETY: the sizes and buffers are those of `list`.
        let paths = list(
            |size| unsafe { CM_Get_Device_ID_List_SizeW(size, class.as_ptr(), only) },
            |to, room| unsafe { CM_Get_Device_ID_ListW(class.as_ptr(), to, room, only) },
        );
        paths.into_iter().map(plugged).collect()
    }
}

fn plugged(path: String) -> Plugged {
    let Some(node) = Node::at(&path) else {
        return Plugged {
            path,
            ..Plugged::default()
        };
    };
    let ids = node.property(&DEVPKEY_Device_HardwareIds, DEVPROP_TYPE_STRING_LIST);
    Plugged {
        hardware_ids: ids.map(|ids| texts(&letters(&ids))).unwrap_or_default(),
        product: node.product(&path),
        path,
    }
}

/// A device in the tree of Windows.
#[derive(Clone, Copy)]
struct Node(u32);

impl Node {
    fn at(path: &str) -> Option<Self> {
        let (mut node, path) = (0, wide(path));
        // SAFETY: the text lives until the call returns.
        let found =
            unsafe { CM_Locate_DevNodeW(&mut node, path.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) };
        (found == CR_SUCCESS).then_some(Self(node))
    }

    fn property(self, key: &DEVPROPKEY, wanted: u32) -> Option<Vec<u8>> {
        property(wanted, |kind, to, size| {
            // SAFETY: the pointers are those of `property`.
            unsafe { CM_Get_DevNode_PropertyW(self.0, key, kind, to, size, 0) }
        })
    }

    fn text(self, key: &DEVPROPKEY) -> Option<String> {
        self.property(key, DEVPROP_TYPE_STRING)
            .and_then(|b| text(&b))
    }

    fn parent(self) -> Option<Self> {
        let mut parent = 0;
        // SAFETY: only writes the number.
        let found = unsafe { CM_Get_Parent(&mut parent, self.0, 0) };
        (found == CR_SUCCESS).then_some(Self(parent))
    }

    /// The keyboard part of a USB device often has no name of its own, but the
    /// device around it does.
    fn product(self, path: &str) -> Option<String> {
        const LEVELS: usize = 3;
        let mut node = self;
        for _ in 0..LEVELS {
            if let Some(name) = node.text(&DEVPKEY_Device_BusReportedDeviceDesc) {
                return Some(name);
            }
            node = node.parent()?;
            // Above it is a hub, with a name that says nothing.
            if !same_device(path, &node.text(&DEVPKEY_Device_InstanceId)?) {
                return None;
            }
        }
        None
    }
}

/// A list of texts from Windows: first its size, then the list. It can grow in
/// between.
fn list(size: impl Fn(*mut u32) -> u32, get: impl Fn(*mut u16, u32) -> u32) -> Vec<String> {
    const TRIES: u32 = 3;
    for _ in 0..TRIES {
        let mut room = 0;
        if size(&mut room) != CR_SUCCESS {
            break;
        }
        let mut letters = vec![0u16; room as usize];
        match get(letters.as_mut_ptr(), room) {
            CR_SUCCESS => return texts(&letters),
            CR_BUFFER_SMALL => {}
            _ => break,
        }
    }
    Vec::new()
}

/// The bytes of a property, if it is there and of this kind.
fn property(wanted: u32, get: impl Fn(*mut u32, *mut u8, *mut u32) -> u32) -> Option<Vec<u8>> {
    const ROOM: u32 = 8 * 1024;
    let mut bytes = vec![0u8; ROOM as usize];
    let (mut kind, mut size) = (0, ROOM);
    if get(&mut kind, bytes.as_mut_ptr(), &mut size) != CR_SUCCESS || kind != wanted {
        return None;
    }
    bytes.truncate(size as usize);
    Some(bytes)
}

fn letters(bytes: &[u8]) -> Vec<u16> {
    let two = |two: &[u8]| two.try_into().map_or(0, u16::from_le_bytes);
    bytes.chunks_exact(2).map(two).collect()
}

fn texts(letters: &[u16]) -> Vec<String> {
    let texts = letters.split(|letter| *letter == 0);
    let texts = texts.filter(|text| !text.is_empty());
    texts.map(String::from_utf16_lossy).collect()
}

fn text(bytes: &[u8]) -> Option<String> {
    texts(&letters(bytes)).into_iter().next()
}

/// Asks from now on, on a thread of its own: a driver that does not answer must
/// not stop the keys. Returns what is known at the start.
///
/// # Errors
///
/// When there is no thread for it.
pub fn follow(front: &Arc<Front>, wake: Waker) -> Result<Seen, OsError> {
    let (news, changed) = channel();
    let _ = NEWS.set(news);
    let (first, is_first) = sync_channel(1);
    let to = Arc::clone(front);
    let say = move |seen| {
        to.drivers_say(seen);
        wake();
        let _ = first.try_send(());
    };
    let thread = std::thread::Builder::new().name("drivers".into());
    let thread = thread.spawn(move || keep_asking(&Real, &changed, Patience::USUAL, say));
    thread.map_err(|e| OsError(format!("the keyboard drivers cannot be asked: {e}")))?;
    let _ = is_first.recv_timeout(FIRST);
    Ok(front.lock().seen.take().unwrap_or_default())
}

/// Keyboards came or went, or may have.
pub fn changed() {
    if let Some(news) = NEWS.get() {
        let _ = news.send(());
    }
}

/// Asks once.
///
/// # Errors
///
/// When a driver does not answer.
pub fn once() -> Result<Seen, OsError> {
    let (tell, told) = sync_channel(1);
    std::thread::spawn(move || tell.send(look(&Real)));
    told.recv_timeout(2 * FIRST)
        .map_err(|_| OsError("the driver that marks keyboards does not answer".into()))
}
