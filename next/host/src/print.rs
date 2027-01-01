//! Answers for people, or as JSON.

use serde_json::Value;

use crate::protocol::{
    Answer, Body, Changed, Device, DeviceState, Ended, Explained, ExplainedBefore, Fault, Mode,
    Refused, Status,
};

/// Prints what the service said: JSON to standard output, or text, with errors
/// going to standard error.
pub fn body(body: &Body, json: bool) {
    if json {
        match serde_json::to_string(body) {
            Ok(text) => println!("{text}"),
            Err(e) => eprintln!("Error: {e}"),
        }
        return;
    }
    match body {
        Body::Ok(answer) => self::answer(answer),
        Body::Error(fault) => self::fault(fault),
    }
}

fn fault(fault: &Fault) {
    eprintln!("Error: {}", fault.message);
    for problem in &fault.problems {
        eprintln!("  {problem}");
    }
}

fn answer(answer: &Answer) {
    match answer {
        Answer::Done => println!("Done"),
        Answer::Status(status) | Answer::News { status } => self::status(status),
        Answer::Rules { text, .. } => print!("{text}"),
        Answer::Inspection { live: Some(view) } => print!("{}", view.text),
        Answer::Inspection { live: None } => println!("No profile loaded"),
        Answer::ConfirmOnKeyboard { text, seconds, .. } => {
            println!("{text} You have {seconds:.0} seconds.");
        }
        Answer::RecordBegan { seconds } => println!(
            "Recording for {:.0} minutes at most. Only this program can read it.",
            seconds / 60.0
        ),
        Answer::RecordRefused { because } => refused(*because),
        Answer::RecordEnded { because } => record_ended(*because),
        Answer::Devices { devices } if devices.is_empty() => println!("No keyboard found"),
        Answer::Devices { devices } => devices.iter().for_each(device),
        Answer::Profiles { profiles } => {
            for profile in profiles {
                let mark = if profile.in_use { "*" } else { " " };
                println!("{mark} {:<24} {}", profile.name, profile.form);
            }
        }
        Answer::Checked {
            rules,
            layers,
            notes,
            ..
        } => {
            println!("{rules} rules, {} layers", layers.len());
            notes.iter().for_each(|n| println!("note: {n}"));
        }
        Answer::Trial {
            profile,
            seconds,
            notes,
        } => {
            notes.iter().for_each(|n| println!("note: {n}"));
            println!(
                "\"{profile}\" is in use for {seconds:.0} s, or until this program ends. \
                 `keyrx profiles keep` keeps it."
            );
        }
        Answer::TrialEnded {
            profile,
            kept,
            because,
        } => trial_ended(profile, *kept, *because),
        Answer::Why { before, now } => {
            for ExplainedBefore { part, changed, .. } in before {
                why(part);
                let how = match changed {
                    Changed::TrialBegan => "another profile was tried",
                    Changed::TrialEnded => "the rules from before came back",
                };
                println!("--- the rules changed: {how} ---");
            }
            why(now);
        }
        Answer::Saved {
            before, recording, ..
        } => {
            before.iter().for_each(|part| print!("{}", part.recording));
            print!("{recording}");
        }
        Answer::Confirm {
            readable,
            everything,
        } => confirm(readable, *everything),
    }
}

fn status(status: &Status) {
    let mode = match status.mode {
        Mode::Remapping => "remapping",
        Mode::NoProfile => "no profile chosen; the keyboards are untouched",
        Mode::Paused => "paused; the keyboards are untouched",
        Mode::Emergency => "stopped by the emergency keys; the keyboards are untouched",
        Mode::PassThrough => {
            "it crashed too often, or crashes cannot be counted; the keyboards are untouched"
        }
        Mode::StandingBy => "standing by; the keyboards are untouched",
        Mode::PlainKeys => "a program wants to see keys as they are printed",
    };
    println!("{mode}");
    if let Some(profile) = &status.profile {
        println!("profile    {profile}");
    }
    if let Some(left) = status.trial_seconds_left {
        println!("on trial   {left:.0} s left");
    }
    println!("keyboards  {} held", status.keyboards_held);
    if !status.layers_on.is_empty() {
        println!("layers on  {}", status.layers_on.join(", "));
    }
    if status.recording {
        let who = status.recording_for.as_deref().unwrap_or("a program");
        let left = status.recording_seconds_left.unwrap_or_default();
        println!("RECORDING  for {who}, {left:.0} s left");
    }
    if let Some(left) = status.record_seconds_left {
        println!("waiting    {left:.0} s left to confirm a recording on the keyboard");
    }
    if let Some(who) = &status.in_front_from {
        println!("in front   told by {who}");
    }
    if status.crashes_in_a_row > 0 {
        println!("crashes    {} in a row", status.crashes_in_a_row);
    }
    status.notes.iter().for_each(|n| println!("note: {n}"));
}

fn device(device: &Device) {
    let state = match device.state {
        DeviceState::NotChosen => "not chosen",
        DeviceState::Untouched => "untouched",
        DeviceState::WaitingForKeysUp => "waiting until its keys are up",
        DeviceState::Held => "in use",
        DeviceState::Failed => "failed",
        DeviceState::NoService => "",
    };
    let problem = device.problem.as_deref().unwrap_or_default();
    let line = format!("{:<40} {state} {problem}", device.name);
    println!("{}", line.trim_end());
}

fn refused(because: Refused) {
    let why = match because {
        Refused::Time => "nobody confirmed it on the keyboard",
        Refused::Asked => "somebody asked to stop it",
        Refused::Away => "the screen was locked, or another user is there",
        Refused::Stopped => "the keyboards or the rules changed meanwhile",
    };
    println!("Nothing is recorded: {why}");
}

fn record_ended(because: Refused) {
    let why = match because {
        Refused::Time => "its time is over",
        Refused::Asked => "as asked",
        Refused::Away => "the screen was locked, or another user is there",
        Refused::Stopped => "the keyboards are not used any more",
    };
    println!("The recording is over and forgotten: {why}");
}

fn trial_ended(profile: &str, kept: bool, because: Ended) {
    if kept {
        println!("\"{profile}\" is kept");
        return;
    }
    let why = match because {
        Ended::Time => "nobody kept it",
        Ended::Kept | Ended::Asked => "as asked",
        Ended::ClientGone => "the program that tried it is gone",
        Ended::Emergency => "the emergency keys were pressed",
        Ended::Replaced => "another profile is tried",
        Ended::Stopped => "the service stops",
    };
    println!("\"{profile}\" is not used any more: {why}");
}

fn why(part: &Explained) {
    if part.in_the_middle {
        eprintln!(
            "The recording begins while a key was down: until its release, answers can be wrong."
        );
    }
    for (at, card) in part.cards.iter().enumerate() {
        let text = |name: &str| card.get(name).and_then(Value::as_str).unwrap_or("?");
        let sent = card.get("sent").and_then(Value::as_array);
        let sent: Vec<&str> = sent
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let sent = if sent.is_empty() {
            "—".to_owned()
        } else {
            sent.join(" ")
        };
        let place = part.places.get(at).and_then(Option::as_ref);
        let place = place.map(|p| format!("  ({}, line {})", p.file, p.line));
        println!(
            "{:<12} → {sent:<12} {}{}",
            text("key"),
            text("because"),
            place.unwrap_or_default()
        );
    }
}

fn confirm(readable: &[String], everything: bool) {
    if everything {
        eprintln!("Every key that was typed would be readable in the file.");
    } else {
        let keys = readable.join(", ");
        eprintln!("These keys can type something and would be readable in the file: {keys}");
    }
    eprintln!("Nothing was written. Say --yes if that is all right.");
}
