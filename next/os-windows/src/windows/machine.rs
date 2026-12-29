//! The [`Machine`] that is really there.

use std::ptr::null;
use std::sync::Arc;

use keyrx_engine::Micros;
use keyrx_host::os::{OsError, Waker};
use windows_sys::Win32::Foundation::ERROR_ALREADY_EXISTS;
use windows_sys::Win32::System::Threading::{
    CancelWaitableTimer, CreateEventW, CreateMutexW, CreateWaitableTimerExW, SetEvent,
    SetWaitableTimer, WaitForMultipleObjects, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE,
    TIMER_ALL_ACCESS,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetLastInputInfo, MapVirtualKeyW, SendInput, INPUT, INPUT_0,
    INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
    LASTINPUTINFO, MAPVK_VK_TO_VSC_EX, VK_LSHIFT, VK_NUMLOCK, VK_RSHIFT,
};

use super::hook::HookThread;
use super::{last_error, now, why, wide, Handle};
use crate::board::Board;
use crate::caps::ASK_FOR_RELEASE;
use crate::front::{Front, ASKS_FOR_RELEASE, QUESTION};
use crate::keys::{never_ends, Place, Raw};
use crate::machine::{Machine, Pad, Press};
use crate::sent::{Event, SHIFTS};

/// One keyrx for each session: two would stop each other's keys.
const ONLY_ONE: &str = "Local\\keyrx-next-keyboard";

/// Wakes the loop. It stays as long as the process.
struct Bell(Handle);

pub struct Real {
    front: Arc<Front>,
    bell: Arc<Bell>,
    timer: Handle,
    hook: HookThread,
    only_one: Option<Handle>,
}

impl Real {
    /// # Errors
    ///
    /// When Windows gives no thread or timer.
    pub fn open(front: &Arc<Front>, board: &'static Board) -> Result<Self, OsError> {
        let failed = |e: std::io::Error| OsError(format!("keyrx cannot start: {e}"));
        // SAFETY: plain calls without names; every handle is closed once.
        let (bell, timer) = unsafe {
            let bell = Handle::new(CreateEventW(null(), 0, 0, null()));
            let precise = CREATE_WAITABLE_TIMER_HIGH_RESOLUTION;
            let timer = |how| CreateWaitableTimerExW(null(), null(), how, TIMER_ALL_ACCESS);
            // Before Windows 10 1803 there are only coarse ones.
            let timer = Handle::new(timer(precise)).or_else(|_| Handle::new(timer(0)));
            (bell.map_err(failed)?, timer.map_err(failed)?)
        };
        let bell = Arc::new(Bell(bell));
        let hook = HookThread::start(Arc::clone(front), ring(&bell), board)?;
        Ok(Self {
            front: Arc::clone(front),
            bell,
            timer,
            hook,
            only_one: None,
        })
    }

    /// The thread to ask for a sign of life.
    #[must_use]
    pub fn hook_thread(&self) -> u32 {
        self.hook.id()
    }
}

fn ring(bell: &Arc<Bell>) -> Waker {
    let bell = Arc::clone(bell);
    // SAFETY: the handle lives as long as this function that has it.
    Arc::new(move || unsafe {
        SetEvent(bell.0.raw());
    })
}

/// Sends in this order and says how many Windows took. The watchdog uses it,
/// too.
#[must_use]
pub fn send(presses: &[Press]) -> usize {
    let events: Vec<Event> = presses.iter().map(|press| Event::of(*press)).collect();
    send_events(&events)
}

fn send_events(events: &[Event]) -> usize {
    let inputs: Vec<INPUT> = events.iter().map(input).collect();
    let taken = send_inputs(&inputs);
    let taken = events.iter().take(taken);
    taken.filter(|event| event.asked_for).count()
}

/// For the hook, while Windows waits for its answer to `CapsLock`.
pub fn ask_for_release() {
    send_inputs(&ASK_FOR_RELEASE.map(|press| input(&Event::hidden(press, ASKS_FOR_RELEASE))));
}

fn send_inputs(inputs: &[INPUT]) -> usize {
    let count = u32::try_from(inputs.len()).unwrap_or(0);
    // SAFETY: as many structures as said, which live until the call returns.
    let taken = unsafe { SendInput(count, inputs.as_ptr(), size_of::<INPUT>() as i32) };
    taken as usize
}

fn input(event: &Event) -> INPUT {
    let press = event.press;
    let mut send = press.place.send();
    send.vk = event.vk.unwrap_or(send.vk);
    let mut flags = if send.vk == 0 { KEYEVENTF_SCANCODE } else { 0 };
    if send.extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if !press.down {
        flags |= KEYEVENTF_KEYUP;
    }
    let ki = KEYBDINPUT {
        wVk: send.vk,
        wScan: send.scan,
        dwFlags: flags,
        time: 0,
        dwExtraInfo: event.extra,
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki },
    }
}

/// What Windows believes to be down, by the layout of this moment.
#[must_use]
pub fn down() -> Vec<Place> {
    /// Mouse buttons and the like come first; these three stand for left and
    /// right together.
    const FIRST: u32 = 0x08;
    const BOTH_SIDES: [u32; 3] = [0x10, 0x11, 0x12];
    const EXTENDED: [u32; 2] = [0xE0, 0xE1];
    let is_down = |vk: &u32| {
        // SAFETY: only asks for a number.
        let state = unsafe { GetAsyncKeyState(i32::try_from(*vk).unwrap_or(0)) };
        !BOTH_SIDES.contains(vk) && !never_ends(*vk) && state < 0
    };
    let place = |vk| {
        // SAFETY: only asks for a number.
        let scan = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_VSC_EX) };
        let extended = EXTENDED.contains(&(scan >> 8));
        let scan = scan & 0xFF;
        let raw = Raw {
            scan,
            vk,
            extended,
            ..Raw::default()
        };
        raw.place()
    };
    (FIRST..0xFF).filter(is_down).map(place).collect()
}

/// Releases all that is down, for a service that ended without doing it. A key
/// that a finger still holds is pressed once more by its owner.
pub fn let_go() {
    let _ = crate::output::release(&Board::default(), &down(), send);
}

/// Asks Windows about single keys.
struct Keys;

impl Pad for Keys {
    fn shifts(&self) -> Vec<Place> {
        let numbers = [VK_LSHIFT, VK_RSHIFT];
        // SAFETY: only asks for a number.
        let is_down = |vk: u16| unsafe { GetAsyncKeyState(i32::from(vk)) } < 0;
        let both = SHIFTS.into_iter().zip(numbers);
        both.filter(|(_, vk)| is_down(*vk))
            .map(|(place, _)| place)
            .collect()
    }

    /// Windows keeps the lamps of a thread as they were when it last read its
    /// messages, and this one reads none. A new thread gets them as they are.
    fn num_lock(&self) -> bool {
        // SAFETY: only asks for a number.
        let ask = || unsafe { GetKeyState(i32::from(VK_NUMLOCK)) } & 1 != 0;
        let asked = std::thread::Builder::new().spawn(ask);
        asked.is_ok_and(|asked| asked.join().unwrap_or(false))
    }
}

impl Machine for Real {
    fn now(&self) -> Micros {
        now()
    }

    fn waker(&self) -> Waker {
        ring(&self.bell)
    }

    fn sleep(&mut self, until: Option<Micros>) {
        let left = until.map(|until| until.saturating_sub(now()));
        if left == Some(0) {
            return;
        }
        // Negative: from now on, in steps of 100 ns.
        let due = left.map(|left| i64::try_from(left).map_or(i64::MIN / 2, |left| -10 * left));
        let both = [self.bell.0.raw(), self.timer.raw()];
        // SAFETY: handles of this process that live longer than the calls.
        unsafe {
            let set = due.is_some_and(|due| {
                SetWaitableTimer(self.timer.raw(), &due, 0, None, null(), 0) != 0
            });
            // Without a timer it asks again after a moment.
            let most = if due.is_some() && !set { 1 } else { INFINITE };
            let count = if set { 2 } else { 1 };
            WaitForMultipleObjects(count, both.as_ptr(), 0, most);
            if set {
                CancelWaitableTimer(self.timer.raw());
            }
        }
    }

    fn hook(&mut self, on: bool) -> Result<(), OsError> {
        if on {
            super::fault::at("take");
        }
        let done = self.hook.set(on);
        // Never without the hook: then nobody needs to know what is typed.
        super::past::listen(on && done.is_ok());
        done
    }

    fn look_around(&mut self) -> bool {
        let japanese = super::look::layout_in_front_is_japanese();
        self.front.layout_is(japanese, now());
        super::eyes::look(&[])
    }

    fn send(&mut self, presses: &[Press]) -> usize {
        self.front.while_sending(presses, &Keys, send_events)
    }

    fn used(&self) -> u32 {
        let mut info = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: the structure says its size.
        unsafe { GetLastInputInfo(&mut info) };
        info.dwTime
    }

    fn ask_hook(&mut self) -> bool {
        const NOBODY: Place = Place(0xF0E8);
        let press = Press {
            place: NOBODY,
            down: false,
        };
        send_inputs(&[input(&Event::hidden(press, QUESTION))]) == 1
    }

    fn down(&self) -> Vec<Place> {
        down()
    }

    fn claim(&mut self) -> Result<bool, OsError> {
        if self.only_one.is_some() {
            return Ok(true);
        }
        let name = wide(ONLY_ONE);
        // SAFETY: the name ends with zero.
        let (mutex, there) = unsafe {
            let mutex = CreateMutexW(null(), 0, name.as_ptr());
            (mutex, last_error() == ERROR_ALREADY_EXISTS)
        };
        if mutex.is_null() {
            return Err(OsError(why().to_string()));
        }
        let mutex = Handle::new(mutex).map_err(|e| OsError(e.to_string()))?;
        if there {
            return Ok(false);
        }
        self.only_one = Some(mutex);
        Ok(true)
    }
}
