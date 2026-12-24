//! `keyrx-os-windows-probe`: see `docs/rebuild/24-windows-keyboards.md`.
#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use keyrx_os_windows_probe::simulate;

/// Measures whether a program can know in time from which keyboard a key came.
/// Installs nothing and changes no key.
#[derive(Parser)]
enum Command {
    /// Look only. With --wait-ms every key is held back until its keyboard is
    /// known, at most so long.
    Watch {
        #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u64).range(1..=3600))]
        seconds: u64,
        #[arg(long, value_parser = clap::value_parser!(u64).range(1..=20))]
        wait_ms: Option<u64>,
        /// Also write one line per stroke: times and keyboard number.
        #[arg(long)]
        table: Option<PathBuf>,
    },
    /// Stop every key and send it again. Ends by itself.
    Swallow {
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u64).range(1..=30))]
        seconds: u64,
        #[arg(long)]
        table: Option<PathBuf>,
    },
    /// Made-up typing instead of Windows; runs on any system.
    Simulate {
        #[arg(long, default_value_t = 100_000)]
        keys: usize,
        #[arg(long, default_value_t = 1)]
        seed: u64,
    },
}

const NOTICE: &str = "\
This program sees every key you press while it runs. It keeps only the time,
the order and a number for the keyboard. It never shows or saves which key it
was, and it sends nothing anywhere. Do not type passwords anyway.
To stop at once: hold both Ctrl keys and press Esc, or close this window.
";

fn main() -> ExitCode {
    match Command::parse() {
        Command::Simulate { keys, seed } => {
            print!("{}", simulate::tables(keys, seed));
            ExitCode::SUCCESS
        }
        Command::Watch {
            seconds,
            wait_ms,
            table,
        } => measure(wait_ms.map_or(What::Watch, What::Wait), seconds, table),
        Command::Swallow { seconds, table } => measure(What::Swallow, seconds, table),
    }
}

enum What {
    Watch,
    Wait(u64),
    Swallow,
}

#[cfg(windows)]
fn measure(what: What, seconds: u64, table: Option<PathBuf>) -> ExitCode {
    use keyrx_os_windows_probe::{report, windows};

    let (mode, doing) = match what {
        What::Watch => (windows::Mode::Watch, "Looking only".to_owned()),
        What::Wait(ms) => (
            windows::Mode::Wait(ms * 1000),
            format!("Holding every key back for up to {ms} ms"),
        ),
        What::Swallow => (
            windows::Mode::Swallow,
            "Stopping every key and sending it again".to_owned(),
        ),
    };
    println!("{NOTICE}\n{doing}, for {seconds} s. Type now on each keyboard.");
    let run = match windows::run(mode, seconds) {
        Ok(run) => run,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::from(2);
        }
    };
    println!("\n{}", report::text(&run));
    if let Some(path) = table {
        if let Err(why) = std::fs::write(&path, report::table(&run)) {
            eprintln!("{}: {why}", path.display());
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}

#[cfg(not(windows))]
fn measure(what: What, seconds: u64, _table: Option<PathBuf>) -> ExitCode {
    let asked = match what {
        What::Watch => "watch".to_owned(),
        What::Wait(ms) => format!("watch --wait-ms {ms}"),
        What::Swallow => "swallow".to_owned(),
    };
    eprintln!("{NOTICE}\n`{asked}` for {seconds} s needs Windows. Here only `simulate` runs.");
    ExitCode::from(2)
}
