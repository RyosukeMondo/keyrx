//! Simulated, not Windows: how often a program without a driver would take a
//! key for the wrong keyboard. Not part of the program for the PC.
//! `cargo run --release -p keyrx-os-windows-probe --example simulate`
#![forbid(unsafe_code)]
#![allow(clippy::print_stdout)]

mod correlator;
mod simulation;
mod streams;

type Micros = u64;

/// Made-up key numbers; nothing here comes from a keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stroke {
    key: u16,
    down: bool,
}

impl Stroke {
    fn of(key: u16, down: bool) -> Self {
        Self { key, down }
    }

    fn released(self) -> Self {
        Self::of(self.key, false)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Device(u16);

fn main() {
    print!("{}", simulation::tables(100_000, 1));
}
