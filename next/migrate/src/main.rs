//! `keyrx-migrate`: moves a profile to the new format, or checks the engines.
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use clap::Parser;
use keyrx_core::config::ConfigRoot;
use keyrx_engine::{Keymap, RuleId};
use keyrx_migrate::check::check;
use keyrx_migrate::random::{config, Random};
use keyrx_migrate::report::Report;
use keyrx_migrate::speed::{speed, Cost};
use keyrx_migrate::{convert, load};

/// Moves .rhai and .krx profiles to the new format.
#[derive(Parser)]
enum Command {
    /// Write the profile in the new format, after checking that it behaves the
    /// same as the old one.
    Convert {
        profile: PathBuf,
        /// Where to write; standard output if absent.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Key events to compare the two engines on.
        #[arg(long, default_value_t = 1_000_000)]
        events: u64,
    },
    /// Compare the engines on made-up configurations.
    Fuzz {
        #[arg(long, default_value_t = 1000)]
        configs: u64,
        /// Key events per configuration.
        #[arg(long, default_value_t = 4000)]
        events: u64,
        #[arg(long, default_value_t = 1)]
        seed: u64,
    },
    /// Measure both engines on one key event with this profile.
    Speed {
        profile: PathBuf,
        #[arg(long, default_value_t = 2_000_000)]
        events: usize,
    },
}

/// Through the file format, as a user's machine would read it.
fn through_text(old: &ConfigRoot) -> Result<(String, Keymap, usize)> {
    let converted = convert(old);
    let text = keyrx_config::write(&converted.keymap)?;
    match keyrx_config::parse(&text) {
        Ok(keymap) => Ok((text, keymap, converted.dead.len())),
        Err(problems) => {
            let list: Vec<_> = problems.iter().map(ToString::to_string).collect();
            bail!("{}\n---\n{text}", list.join("\n"))
        }
    }
}

/// Runs `job(worker)` on several threads and adds up the reports.
fn parallel(job: impl Fn(u64) -> Result<Report> + Sync) -> Result<Report> {
    std::thread::scope(|scope| {
        let job = &job;
        let threads: Vec<_> = (0..workers())
            .map(|worker| scope.spawn(move || job(worker)))
            .collect();
        let mut total = Report::default();
        for thread in threads {
            match thread.join() {
                Ok(report) => total.add(report?),
                Err(_) => bail!("a worker stopped"),
            }
        }
        Ok(total)
    })
}

fn workers() -> u64 {
    let n = std::thread::available_parallelism().map_or(1, |n| n.get() / 2);
    n.clamp(1, 8) as u64
}

fn show(report: &Report) -> ExitCode {
    eprintln!(
        "{} key events in {} streams: {} keys sent, {} tap-or-hold decisions",
        report.events, report.streams, report.sent, report.decided
    );
    eprintln!("  {} streams compared to their end", report.whole);
    eprintln!(
        "  {} steps led away from a difference that chance ran into every time",
        report.led
    );
    for (cause, streams) in &report.ended {
        eprintln!("  {streams} streams ended early: {cause:?}");
    }
    eprintln!("  {} differences", report.differences.len());
    for difference in report.differences.iter().take(2) {
        eprintln!("\nseed {} event {}", difference.seed, difference.event);
        for line in &difference.before {
            eprintln!("  {line}");
        }
        eprintln!("  old {:?}\n  new {:?}", difference.old, difference.new);
    }
    ExitCode::from(u8::from(!report.differences.is_empty()))
}

/// Lines of the rules that no key of the comparison got to.
fn unused(report: &Report, keymap: &Keymap) -> Vec<String> {
    let mut lines = Vec::new();
    for (index, block) in keymap.blocks.iter().enumerate() {
        for (id, rule) in (0..).map(RuleId).zip(block.rules()) {
            if !report.used.contains(&(index, id)) {
                lines.push(rule.line.to_string());
            }
        }
    }
    lines
}

/// The result must not take the place of the old profile, or of any file. Said
/// before the comparison, which takes long.
fn check_new(path: &Path) -> Result<()> {
    if path.symlink_metadata().is_ok() {
        bail!(
            "{} already exists; name a new file, this program does not replace any",
            path.display()
        );
    }
    let old = ["rhai", "krx"]
        .iter()
        .any(|e| path.extension().is_some_and(|x| x == *e));
    if old {
        bail!(
            "{} would look like an old profile; its name has to end differently",
            path.display()
        );
    }
    Ok(())
}

fn write_new(path: &Path, text: &str) -> Result<()> {
    use std::io::Write;
    let file = std::fs::File::options()
        .write(true)
        .create_new(true)
        .open(path);
    file.and_then(|mut f| f.write_all(text.as_bytes()))
        .with_context(|| format!("writing {}", path.display()))
}

fn main() -> Result<ExitCode> {
    match Command::parse() {
        Command::Convert {
            profile,
            out,
            events,
        } => {
            if let Some(path) = &out {
                check_new(path)?;
            }
            let old = load(&profile)?;
            let (text, keymap, dead) = through_text(&old)?;
            let keymap = Arc::new(keymap);
            let each = events.max(1_000).div_ceil(workers());
            let report = parallel(|w| Ok(check(&old, &keymap, (w + 1) << 40, each)))?;
            if dead > 0 {
                eprintln!("{dead} rules never did anything and were left out");
            }
            let code = show(&report);
            let unused = unused(&report, &keymap);
            if !unused.is_empty() {
                let lines = unused.join(", ");
                eprintln!("  never used in the comparison, so not checked: rules in lines {lines}");
            }
            if report.differences.is_empty() {
                match out {
                    Some(path) => write_new(&path, &text)?,
                    None => print!("{text}"),
                }
            }
            Ok(code)
        }
        Command::Fuzz {
            configs,
            events,
            seed,
        } => {
            let workers = workers();
            let report = parallel(|worker| {
                let mut total = Report::default();
                for at in (worker..configs).step_by(usize::try_from(workers)?) {
                    let seed = (seed << 32) + at;
                    let old = config(&mut Random(seed));
                    let (text, keymap, _) = through_text(&old)?;
                    let report = check(&old, &Arc::new(keymap), seed << 8, events);
                    if !report.differences.is_empty() {
                        eprintln!("---\n{text}---");
                    }
                    total.add(report);
                }
                Ok(total)
            })?;
            Ok(show(&report))
        }
        Command::Speed { profile, events } => {
            let old = load(&profile)?;
            let (_, keymap, _) = through_text(&old)?;
            println!("ns per key event                mean  median  99.9%");
            for (name, cost) in speed(&old, &Arc::new(keymap), events) {
                let Cost { mean, median, p999 } = cost;
                println!("{name:<28} {mean:>7} {median:>7} {p999:>6}");
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}
