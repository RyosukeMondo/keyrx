//! What the counts mean, in one sentence, and the text of the one file.

use std::fmt::Write as _;

use crate::record::{Bus, Record};
use crate::step::{Who, STEPS};
use crate::tally::{Tally, EDGES, KEYBOARDS};

/// A keyboard known later than this makes typing feel slow.
const IN_TIME: i64 = 5_000;
/// Fewer strokes say nothing. Going down and coming up are two.
const ENOUGH: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    TooFew,
    /// The hook can wait for the keyboard.
    InTime,
    /// The keyboard is known only after the hook let the key go.
    TooLate,
    Unclear,
}

/// Judges by the worse of the two keyboards.
#[must_use]
pub fn verdict(record: &Record) -> Verdict {
    if record.tallies.iter().any(|t| t.strokes < ENOUGH) {
        return Verdict::TooFew;
    }
    let share = |t: &Tally| f64::from(t.known_within(IN_TIME)) / f64::from(t.strokes);
    let worst = record.tallies.iter().map(share).fold(1.0, f64::min);
    if worst >= 0.999 {
        Verdict::InTime
    } else if worst <= 0.05 {
        Verdict::TooLate
    } else {
        Verdict::Unclear
    }
}

impl Verdict {
    #[must_use]
    pub fn sentence(self) -> &'static str {
        match self {
            Self::TooFew => {
                "打った回数が足りず、まだ決められません。もう一度、多めに打って測ってください。"
            }
            Self::InTime => "間に合います。ドライバーなしで、キーボードごとの設定ができそうです。",
            Self::TooLate => {
                "間に合いません。キーボードごとの設定には、ドライバーが必要な見込みです。"
            }
            Self::Unclear => "はっきりしません。ファイルの数字を見て決めます。",
        }
    }
}

fn bus(bus: Bus) -> &'static str {
    match bus {
        Bus::BuiltIn => "本体内蔵",
        Bus::Usb => "USB",
        Bus::Bluetooth => "Bluetooth",
        Bus::Remote => "リモート",
        Bus::Other => "その他",
    }
}

/// The text of the file: counts, never a time of a stroke.
#[must_use]
pub fn text(record: &Record) -> String {
    let mut text = String::from("キーボードの測定結果\r\n");
    let _ = write!(text, "結論: {}\r\n\r\n", verdict(record).sentence());
    text.push_str("どのキーか、文字、打った時刻は記録していません。\r\n\r\n");
    text.push_str("見つかった順:\r\n");
    for (at, kind) in record.keyboards.iter().enumerate() {
        let _ = write!(text, "  {}番目: {}\r\n", at + 1, bus(*kind));
    }
    for (step, tally) in STEPS.iter().zip(&record.tallies) {
        let who = match step.who {
            Who::First => 1,
            Who::Second => 2,
        };
        let _ = write!(text, "\r\n[キーボード{who}で打った分]\r\n");
        part(&mut text, tally);
    }
    text
}

fn part(text: &mut String, t: &Tally) {
    let _ = write!(
        text,
        "回数(押すと離すで2回): {}\r\n5ミリ秒以内にキーボードが分かった: {}\r\n\
         30ミリ秒たっても分からない: {}\r\n遅れたので調べなかった: {}\r\n",
        t.strokes,
        t.known_within(IN_TIME),
        t.never,
        t.not_held
    );
    text.push_str("分かるまでの時間(ミリ秒。マイナスは先に分かっていた):\r\n");
    let mut from = None;
    for (at, count) in t.delays.iter().enumerate() {
        let to = EDGES.get(at).copied();
        if *count > 0 {
            let ms = |us: Option<i64>| us.map_or(String::new(), |us| (us as f64 / 1e3).to_string());
            let _ = write!(text, "  {} ~ {}: {count}\r\n", ms(from), ms(to));
        }
        from = to;
    }
    text.push_str("どのキーボードからか:");
    for (at, count) in t.by_keyboard.iter().enumerate() {
        let more = if at + 1 == KEYBOARDS { "以降" } else { "" };
        let _ = write!(text, " {}番目{more}={count}", at + 1);
    }
    text.push_str("\r\n");
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    /// Per keyboard: strokes, and the delay of all of them; `None` is never.
    fn of(keyboards: [(u32, Option<u64>); 2]) -> Verdict {
        let mut record = Record::default();
        for ((strokes, delay), tally) in keyboards.into_iter().zip(&mut record.tallies) {
            tally.strokes = strokes;
            for _ in 0..strokes {
                match delay {
                    Some(delay) => tally.met(0, delay, 0),
                    None => tally.never += 1,
                }
            }
        }
        verdict(&record)
    }

    #[test]
    fn the_sentence_follows_the_counts() {
        let same = |strokes, delay| of([(strokes, delay); 2]);
        assert_eq!(same(100, Some(5_000)), Verdict::InTime);
        assert_eq!(same(100, Some(5_001)), Verdict::TooLate);
        assert_eq!(same(100, None), Verdict::TooLate);
        assert_eq!(same(99, Some(100)), Verdict::TooFew);
    }

    #[test]
    fn the_worse_keyboard_decides() {
        let good = (100, Some(100));
        assert_eq!(of([good, (100, None)]), Verdict::TooLate);
        assert_eq!(of([good, (0, None)]), Verdict::TooFew);
        let mut record = Record::default();
        for tally in &mut record.tallies {
            tally.strokes = 100;
            tally.delays[6] = 99;
            tally.never = 1;
        }
        assert_eq!(verdict(&record), Verdict::Unclear);
    }
}
