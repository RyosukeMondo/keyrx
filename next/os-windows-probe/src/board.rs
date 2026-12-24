//! The memory the two processes share. Counts and a few states, no key and no
//! time of a stroke: this is all that can go from the measuring process to the
//! one with the window.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::SeqCst};

use crate::counts::{Cell, Counts, CELLS, KEYBOARDS, PHASES};

/// How a keyboard is connected: all that is kept of its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    BuiltIn,
    Usb,
    Bluetooth,
    Remote,
    Other,
}

const BUSES: [Bus; 5] = [
    Bus::BuiltIn,
    Bus::Usb,
    Bus::Bluetooth,
    Bus::Remote,
    Bus::Other,
];

impl Bus {
    /// Reads it from the device name of Windows; the name itself is dropped.
    #[must_use]
    pub fn of(name: &str) -> Self {
        let name = name.to_ascii_uppercase();
        // The two are the Bluetooth services for keyboards, old and new.
        if name.contains("{00001124-") || name.contains("{00001812-") {
            Self::Bluetooth
        } else if name.contains("RDP") || name.contains("TERMINPUT") {
            Self::Remote
        } else if name.contains("ACPI#") {
            Self::BuiltIn
        } else if name.contains("HID#VID_") {
            Self::Usb
        } else {
            Self::Other
        }
    }
}

/// Where the measuring process is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Starting,
    Ready,
    /// Windows refused the hook, or Raw Input, with this number.
    NoHook(u32),
    NoRaw(u32),
}

/// All zero is a valid, empty board.
#[repr(C)]
pub struct Board {
    /// Written by the window: whose keys are counted, the phase from 1 (0 is
    /// none), and that it is over.
    window: AtomicU64,
    phase: AtomicU32,
    over: AtomicU32,
    window_beat: AtomicU32,
    /// Written by the measuring process.
    beat: AtomicU32,
    way_out: AtomicU32,
    state: AtomicU32,
    refused: AtomicU32,
    buses: [AtomicU32; KEYBOARDS],
    counts: [[AtomicU32; CELLS]; PHASES],
}

impl Default for Board {
    fn default() -> Self {
        Self {
            window: AtomicU64::default(),
            phase: AtomicU32::default(),
            over: AtomicU32::default(),
            window_beat: AtomicU32::default(),
            beat: AtomicU32::default(),
            way_out: AtomicU32::default(),
            state: AtomicU32::default(),
            refused: AtomicU32::default(),
            buses: Default::default(),
            counts: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU32::default())),
        }
    }
}

impl Board {
    pub fn show_window(&self, window: u64) {
        self.window.store(window, SeqCst);
    }

    #[must_use]
    pub fn window(&self) -> u64 {
        self.window.load(SeqCst)
    }

    pub fn set_phase(&self, phase: Option<usize>) {
        let phase = phase.and_then(|p| u32::try_from(p + 1).ok()).unwrap_or(0);
        self.phase.store(phase, SeqCst);
    }

    #[must_use]
    pub fn phase(&self) -> Option<usize> {
        usize::try_from(self.phase.load(SeqCst))
            .ok()?
            .checked_sub(1)
    }

    pub fn end(&self) {
        self.set_phase(None);
        self.over.store(1, SeqCst);
    }

    #[must_use]
    pub fn is_over(&self) -> bool {
        self.over.load(SeqCst) != 0
    }

    /// A sign of life of the window; the other side looks whether it changes.
    pub fn window_lives(&self) {
        self.window_beat.fetch_add(1, SeqCst);
    }

    #[must_use]
    pub fn window_beat(&self) -> u32 {
        self.window_beat.load(SeqCst)
    }

    /// A sign of life of the measuring process.
    pub fn lives(&self) {
        self.beat.fetch_add(1, SeqCst);
    }

    #[must_use]
    pub fn beat(&self) -> u32 {
        self.beat.load(SeqCst)
    }

    /// Both Ctrl and Esc were pressed.
    pub fn take_way_out(&self) {
        self.way_out.store(1, SeqCst);
    }

    #[must_use]
    pub fn way_out(&self) -> bool {
        self.way_out.load(SeqCst) != 0
    }

    pub fn set_state(&self, state: State) {
        let (state, why) = match state {
            State::Starting => (0, 0),
            State::Ready => (1, 0),
            State::NoHook(why) => (2, why),
            State::NoRaw(why) => (3, why),
        };
        self.refused.store(why, SeqCst);
        self.state.store(state, SeqCst);
    }

    #[must_use]
    pub fn state(&self) -> State {
        let why = self.refused.load(SeqCst);
        match self.state.load(SeqCst) {
            0 => State::Starting,
            1 => State::Ready,
            2 => State::NoHook(why),
            _ => State::NoRaw(why),
        }
    }

    pub fn found(&self, keyboard: usize, bus: Bus) {
        let number = BUSES.iter().position(|b| *b == bus).unwrap_or(0) + 1;
        if let Some(place) = self.buses.get(keyboard) {
            place.store(u32::try_from(number).unwrap_or(0), SeqCst);
        }
    }

    /// The keyboards in order of appearance: this is what "1" means.
    #[must_use]
    pub fn keyboards(&self) -> Vec<Bus> {
        let number = |b: &AtomicU32| usize::try_from(b.load(SeqCst)).ok()?.checked_sub(1);
        let bus = |b| BUSES.get(number(b)?).copied();
        self.buses.iter().map_while(bus).collect()
    }

    pub fn count(&self, phase: usize, cell: Cell) {
        if let Some(cell) = self.counts.get(phase).and_then(|c| c.get(cell.place())) {
            cell.fetch_add(1, SeqCst);
        }
    }

    #[must_use]
    pub fn counts(&self) -> [Counts; PHASES] {
        let read = |row: &[AtomicU32; CELLS]| Counts(row.each_ref().map(|c| c.load(SeqCst)));
        self.counts.each_ref().map(read)
    }

    /// Every number that is in the shared memory, for the test that no key is.
    #[must_use]
    pub fn all_numbers(&self) -> Vec<u64> {
        let states = [
            &self.phase,
            &self.over,
            &self.window_beat,
            &self.beat,
            &self.way_out,
            &self.state,
            &self.refused,
        ];
        let counts = self.counts.iter().flatten();
        let small = states.into_iter().chain(&self.buses).chain(counts);
        let mut all: Vec<u64> = small.map(|n| n.load(SeqCst).into()).collect();
        all.push(self.window());
        all
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn what_one_side_writes_the_other_reads() {
        let board = Board::default();
        assert_eq!((board.phase(), board.state()), (None, State::Starting));
        board.set_phase(Some(2));
        board.count(2, Cell::Called);
        board.set_state(State::NoRaw(5));
        board.found(0, Bus::Bluetooth);
        board.found(1, Bus::BuiltIn);
        assert_eq!((board.phase(), board.state()), (Some(2), State::NoRaw(5)));
        assert_eq!(board.counts()[2].of(Cell::Called), 1);
        assert_eq!(board.keyboards(), [Bus::Bluetooth, Bus::BuiltIn]);
        board.end();
        assert_eq!((board.phase(), board.is_over()), (None, true));
        assert!(board.all_numbers().contains(&5));
    }

    #[test]
    fn no_number_is_left_out_of_the_test_for_keys() {
        let small = Board::default().all_numbers().len() - 1;
        let room = (size_of::<Board>() - size_of::<AtomicU64>()) / size_of::<AtomicU32>();
        // One place may be empty, because `window` asks for steps of 8 bytes.
        assert_eq!(room, small + small % 2);
    }

    #[test]
    fn a_bus_is_all_that_is_kept_of_a_name() {
        let cases = [
            (r"\\?\HID#VID_1234&PID_5678&MI_00#7&1&0&0#{884b}", Bus::Usb),
            (r"\\?\ACPI#PNP0303#4&1&0#{884b}", Bus::BuiltIn),
            (
                r"\\?\HID#{00001812-0000-1000-8000-00805f9b34fb}&Dev_VID&02#8",
                Bus::Bluetooth,
            ),
            (r"\\?\Root#RDP_KBD#0000#{884b}", Bus::Remote),
            ("", Bus::Other),
        ];
        for (name, bus) in cases {
            assert_eq!(Bus::of(name), bus, "{name}");
        }
    }
}
