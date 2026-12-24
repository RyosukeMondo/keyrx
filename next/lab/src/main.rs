//! `keyrx-lab`: asks questions about a recording.
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::{Context, Result};
use clap::Parser;
use keyrx_engine::{Decision, Emit, Keymap, Micros};
use keyrx_journal::{explain, mask, replay, telling_keys, Card, Kind, Language, Recording};

/// Explains recordings and shows what another configuration would do.
#[derive(Parser)]
#[command(version)]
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
    /// anything does, so a recording can serve as a test, and with 2 on errors.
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

/// Every key press and release sent to the computer, and when.
type Sent = Vec<(Micros, Emit)>;

fn cards(recording: &Recording, keymap: &Arc<Keymap>, ja: bool) -> (Vec<Card>, Sent) {
    let language = if ja {
        Language::Japanese
    } else {
        Language::English
    };
    let handled = replay(recording, keymap);
    let cards = explain(recording, &handled, keymap, language);
    let decisions = handled.into_iter().flat_map(|h| h.decisions);
    let sent = decisions.filter_map(|(at, _, decision)| match decision {
        Decision::Sent { key, press } => Some((at, Emit { key, press })),
        _ => None,
    });
    (cards, sent.collect())
}

fn warn(recording: &Recording, keymap: &Keymap, config: &Path) {
    for layer in recording.unknown_layers(keymap) {
        let config = config.display();
        eprintln!("Layer \"{layer}\" was on when the recording began; {config} has no such layer.");
    }
    if recording.start.in_the_middle {
        eprintln!(
            "The recording begins while a key was down: until its release, answers can be wrong."
        );
    }
}

/// Whether a rule says what happens anyway makes no difference.
fn judged(kind: Kind) -> Kind {
    match kind {
        Kind::Unchanged => Kind::Rule,
        other => other,
    }
}

/// Shows the keys that come out differently; whether anything does.
fn diff(recording: &Recording, before: &Arc<Keymap>, new: &Arc<Keymap>, ja: bool) -> bool {
    let (before, sent_before) = cards(recording, before, ja);
    let (after, sent_after) = cards(recording, new, ja);
    let pairs = before.iter().zip(&after);
    let changed: Vec<_> = pairs
        .filter(|(a, b)| a.sent != b.sent || judged(a.kind) != judged(b.kind))
        .collect();
    let (some, all) = (changed.len(), before.len());
    println!("{some} of {all} keys come out differently");
    for (before, after) in &changed {
        println!();
        show(before, false);
        show(after, false);
    }
    let pairs = || sent_before.iter().zip(&sent_after);
    let same = pairs().take_while(|((_, a), (_, b))| a == b).count();
    if same == sent_before.len() && same == sent_after.len() {
        let moved = pairs().map(|((a, _), (b, _))| a.abs_diff(*b)).max();
        if let Some(most) = moved.filter(|&most| most > 0) {
            println!(
                "The same keys are sent, but up to {} ms earlier or later",
                most.div_ceil(1000)
            );
        }
    } else if changed.is_empty() {
        println!("But they are pressed and released in another order:");
        for (name, sent) in [("before", &sent_before), ("after", &sent_after)] {
            let from = sent.iter().skip(same).take(6);
            let from: Vec<String> = from
                .map(|(_, e)| {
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

fn main() -> ExitCode {
    run().unwrap_or_else(|error| {
        eprintln!("Error: {error:?}");
        ExitCode::from(2)
    })
}

fn run() -> Result<ExitCode> {
    match Command::parse() {
        Command::Explain {
            recording: path,
            config: keymap,
            steps,
            json,
            ja,
        } => {
            let (recording, keymap, path) = (recording(&path)?, config(&keymap)?, keymap);
            warn(&recording, &keymap, &path);
            let (cards, _) = cards(&recording, &keymap, ja);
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
            let (old, changed) = (config(&before)?, config(&new)?);
            warn(&recording, &old, &before);
            warn(&recording, &changed, &new);
            let differs = diff(&recording, &old, &changed, ja);
            return Ok(ExitCode::from(u8::from(differs)));
        }
        Command::Mask {
            recording: path,
            config: keymap,
        } => {
            let (recording, keymap) = (recording(&path)?, config(&keymap)?);
            let telling = telling_keys(&keymap);
            let telling: Vec<_> = telling.iter().filter_map(|k| k.name()).collect();
            if !telling.is_empty() {
                let list = telling.join(", ");
                eprintln!(
                    "Not hidden, because they decide something, although they can type: {list}"
                );
            }
            print!("{}", mask(&recording, &keymap).to_text()?);
        }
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
