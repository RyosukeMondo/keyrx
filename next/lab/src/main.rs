//! `keyrx-lab`: asks questions about a recording.
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::{Context, Result};
use clap::Parser;
use keyrx_engine::{Emit, Keymap};
use keyrx_journal::{explain, mask, replay, Card, Language, Recording};

/// Explains recordings and shows what another configuration would do.
#[derive(Parser)]
enum Command {
    /// Say for every key what it did and why.
    Explain {
        recording: PathBuf,
        #[arg(long)]
        config: PathBuf,
        /// Show every step, not only the answer.
        #[arg(long)]
        steps: bool,
        /// Print JSON for other programs.
        #[arg(long)]
        json: bool,
        /// Explain in Japanese.
        #[arg(long)]
        ja: bool,
    },
    /// Show what changes if `new` is used instead of `config`. Exits with 1 if
    /// anything does, so a recording can serve as a test.
    Diff {
        recording: PathBuf,
        #[arg(long)]
        config: PathBuf,
        #[arg(long)]
        new: PathBuf,
        #[arg(long)]
        ja: bool,
    },
    /// Hide what was typed, keeping how it was decided.
    Mask {
        recording: PathBuf,
        #[arg(long)]
        config: PathBuf,
    },
    /// Check a configuration file.
    Check { config: PathBuf },
}

fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))
}

fn config(path: &Path) -> Result<Arc<Keymap>> {
    keyrx_config::parse(&read(path)?)
        .map(Arc::new)
        .map_err(|problems| {
            let list = problems.iter().map(|p| format!("{}: {p}", path.display()));
            anyhow::anyhow!(list.collect::<Vec<_>>().join("\n"))
        })
}

fn recording(path: &Path) -> Result<Recording> {
    Recording::from_text(&read(path)?).with_context(|| path.display().to_string())
}

/// The cards, and every key press and release sent to the computer.
fn cards(recording: &Recording, keymap: &Arc<Keymap>, ja: bool) -> (Vec<Card>, Vec<Emit>) {
    let language = if ja {
        Language::Japanese
    } else {
        Language::English
    };
    let handled = replay(recording, keymap);
    let cards = explain(recording, &handled, keymap, language);
    (cards, handled.into_iter().flat_map(|h| h.sent).collect())
}

fn warn(recording: &Recording) {
    if recording.start.in_the_middle {
        eprintln!("The recording begins while a key was down: the first answers can be wrong.");
    }
}

/// Shows the keys that come out differently; whether anything does.
fn diff(recording: &Recording, before: &Arc<Keymap>, new: &Arc<Keymap>, ja: bool) -> bool {
    let (before, sent_before) = cards(recording, before, ja);
    let (after, sent_after) = cards(recording, new, ja);
    let pairs = before.iter().zip(&after);
    let changed: Vec<_> = pairs
        .filter(|(a, b)| a.sent != b.sent || a.kind != b.kind)
        .collect();
    let (some, all) = (changed.len(), before.len());
    println!("{some} of {all} keys come out differently");
    for (before, after) in &changed {
        println!();
        show(before, false);
        show(after, false);
    }
    if changed.is_empty() && sent_before != sent_after {
        let pairs = sent_before.iter().zip(&sent_after);
        let at = pairs.take_while(|(a, b)| a == b).count();
        println!("But they are pressed and released in another order:");
        for (name, sent) in [("before", &sent_before), ("after", &sent_after)] {
            let from = sent.iter().skip(at).take(6);
            let from: Vec<String> = from
                .map(|e| {
                    let arrow = if e.press { "down" } else { "up" };
                    format!("{} {arrow}", e.key.name().unwrap_or("•"))
                })
                .collect();
            println!("  {name:<7} {}", from.join(", "));
        }
    }
    !changed.is_empty() || sent_before != sent_after
}

fn show(card: &Card, steps: bool) {
    let sent = match card.sent.as_slice() {
        [] => "—".to_owned(),
        sent => sent.join(" "),
    };
    let at = card.pressed / 1000;
    println!("{at:>7} ms  {:<12} → {sent:<12} {}", card.key, card.because);
    if steps {
        for step in &card.steps {
            println!("{:>14} ms  {}", step.at / 1000, step.text);
        }
    }
}

fn main() -> Result<ExitCode> {
    match Command::parse() {
        Command::Explain {
            recording: path,
            config: keymap,
            steps,
            json,
            ja,
        } => {
            let recording = recording(&path)?;
            warn(&recording);
            let (cards, _) = cards(&recording, &config(&keymap)?, ja);
            if json {
                println!("{}", serde_json::to_string_pretty(&cards)?);
            } else {
                cards.iter().for_each(|card| show(card, steps));
            }
        }
        Command::Diff {
            recording: path,
            config: before,
            new,
            ja,
        } => {
            let recording = recording(&path)?;
            if recording.masked {
                println!(
                    "The recording is masked: hidden keys are compared as if no rule was for them."
                );
            }
            warn(&recording);
            let differs = diff(&recording, &config(&before)?, &config(&new)?, ja);
            return Ok(ExitCode::from(u8::from(differs)));
        }
        Command::Mask {
            recording: path,
            config: keymap,
        } => print!(
            "{}",
            mask(&recording(&path)?, &*config(&keymap)?).to_text()?
        ),
        Command::Check { config: path } => {
            let keymap = config(&path)?;
            let rules: usize = keymap.blocks.iter().map(|b| b.rules().len()).sum();
            println!("{rules} rules, {} layers", keymap.layers.len());
            for note in keyrx_config::notes(&keymap) {
                println!("note: {note}");
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
