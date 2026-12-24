//! What the counts mean, in words, and the text of the files.

use std::fmt::Write as _;

use crate::board::Bus;
use crate::counts::{Cell, Counts, EDGES, KEYBOARDS, PHASES};
use crate::guide::STEPS;
use crate::reason::Reason;

/// A keyboard known later than this makes typing feel slow.
const IN_TIME: i64 = 5_000;
/// Fewer strokes say nothing. Going down and coming up are two.
const FEWEST: u32 = 100;

/// All that is known at the end of a run, or of a check that failed.
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub counts: [Counts; PHASES],
    pub buses: Vec<Bus>,
    pub keyboards: [Option<usize>; STEPS],
    /// Programs that change keys and ran while keys were counted.
    pub remappers: Vec<&'static str>,
    pub tries: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The hook can wait for the keyboard.
    InTime,
    /// The keyboard is known only after the hook let the key go.
    TooLate,
    /// A view was missing for this step.
    Missing(usize, Reason),
    TooFew,
    /// The PC was late so often that keys were let go without a wait.
    Slow,
    /// The step was typed on another keyboard.
    WrongKeyboard(usize),
    /// Another program took the keys, so the numbers say nothing.
    Disturbed,
    Unclear,
}

impl Outcome {
    fn steps(&self) -> impl Iterator<Item = &Counts> {
        self.counts.iter().skip(STEPS)
    }

    /// Judges by the worse of the two keyboards.
    #[must_use]
    pub fn verdict(&self) -> Verdict {
        for (step, counts) in self.steps().enumerate() {
            let reason = Reason::of(counts);
            if reason != Reason::Works {
                return Verdict::Missing(step, reason);
            }
            let expected = self.keyboards.get(step).copied().flatten();
            if counts.most_used() != expected {
                return Verdict::WrongKeyboard(step);
            }
        }
        let typed = |c: &Counts| c.of(Cell::Strokes) + c.of(Cell::NotHeld);
        if self.steps().any(|c| c.of(Cell::Strokes) < FEWEST) {
            return match self.steps().all(|c| typed(c) >= FEWEST) {
                true => Verdict::Slow,
                false => Verdict::TooFew,
            };
        }
        if self.steps().any(|c| share(c, c.of(Cell::Never)) > 0.5) {
            return Verdict::Disturbed;
        }
        let known = |c: &Counts| share(c, c.known_within(IN_TIME));
        let worst = self.steps().map(known).fold(1.0, f64::min);
        if worst >= 0.999 {
            Verdict::InTime
        } else if worst <= 0.05 {
            Verdict::TooLate
        } else {
            Verdict::Unclear
        }
    }

    fn second_is_first(&self) -> bool {
        let [_, second, ..] = &self.counts;
        let [first, found] = self.keyboards;
        first.is_some() && found.is_none() && second.most_used() == first
    }

    /// The result in words, for the window and the file. Lines are short.
    #[must_use]
    pub fn sentence(&self) -> String {
        match self.verdict() {
            Verdict::InTime => "間に合います。\n\
                ドライバーなしで、キーボードごとの設定ができそうです。"
                .to_owned(),
            Verdict::TooLate => "間に合いません。\n\
                キーボードごとの設定には、ドライバーが必要な見込みです。"
                .to_owned(),
            Verdict::Missing(step, reason) => {
                format!("決められません。{}で:\n{}", name(step), reason.sentence())
            }
            Verdict::TooFew => format!(
                "決められません。数えた回数が少なすぎます({})。\n\
                 どちらも{FEWEST}回以上必要です。",
                self.each(|c| format!("{}回", c.of(Cell::Strokes)))
            ),
            Verdict::Slow => format!(
                "決められません。キーは届いたが、PCが遅れたため測れませんでした。\n({})\n\
                 重いソフトを閉じ、この窓を閉じて、もう一度測ってください。",
                self.each(|c| format!("遅れ{}回", c.of(Cell::NotHeld)))
            ),
            Verdict::WrongKeyboard(step) => format!(
                "決められません。{}の番に、\n別のキーボードで多く打たれました。",
                name(step)
            ),
            Verdict::Disturbed => format!(
                "決められません。Raw Inputに出てこないキーが多すぎます({})。\n\
                 ほかのソフトがキーを止めて、打ち直している見込みです。",
                self.each(|c| percent(share(c, c.of(Cell::Never))))
            ),
            Verdict::Unclear => format!(
                "はっきりしません。\n5ミリ秒以内に分かった割合: {}。\n理由の見込み: {}",
                self.each(|c| percent(share(c, c.known_within(IN_TIME)))),
                self.why_unclear()
            ),
        }
    }

    fn each(&self, f: impl Fn(&Counts) -> String) -> String {
        let one = |(n, c): (usize, &Counts)| format!("{}は{}", n + 1, f(c));
        self.steps()
            .enumerate()
            .map(one)
            .collect::<Vec<_>>()
            .join("、")
    }

    fn why_unclear(&self) -> &'static str {
        let known: Vec<f64> = self
            .steps()
            .map(|c| share(c, c.known_within(IN_TIME)))
            .collect();
        let most = known.iter().copied().fold(0.0, f64::max);
        let least = known.iter().copied().fold(1.0, f64::min);
        let slow = |c: &Counts| c.matched() - c.known_within(IN_TIME);
        if self.steps().any(|c| c.of(Cell::Never) > slow(c)) {
            "Raw Inputに出てこないキーがあったため。"
        } else if most >= 0.999 && least < 0.5 {
            "キーボードによって、届く早さが違うため。"
        } else if least >= 0.9 {
            "ほとんど間に合うが、ときどき遅れるため。"
        } else {
            "間に合う時と、間に合わない時があるため。"
        }
    }

    /// The text of a file: counts, never a time of a stroke.
    #[must_use]
    pub fn text(&self, finished: bool) -> String {
        let mut text = String::from("キーボードの測定(2回目の版)\n");
        if finished {
            let _ = writeln!(text, "結論: {}", self.sentence());
        } else {
            text.push_str("測定の前か途中の記録です。\n");
        }
        text.push_str("\nどのキーか、文字、打った時刻は記録していません。\n");
        let _ = writeln!(text, "届くかの確認: {}回目", self.tries);
        let left = match self.remappers.is_empty() {
            true => "なし".to_owned(),
            false => format!("{}(数字が変わることがあります)", self.remappers.join("、")),
        };
        let _ = writeln!(text, "動いたままの、キーを変えるソフト: {left}");
        for (at, kind) in self.buses.iter().enumerate() {
            let _ = writeln!(text, "見つかったキーボード {}番目: {}", at + 1, bus(*kind));
        }
        if self.second_is_first() {
            text.push_str("2台目の確認に、1台目と同じキーボードのキーだけが届きました。\n");
        }
        let titles = ["確認・1", "確認・2", "測定・1", "測定・2"];
        for (title, counts) in titles.iter().zip(&self.counts) {
            if *counts == Counts::default() && !finished {
                let _ = writeln!(text, "\n[{title}] 1回も数えていません。");
                continue;
            }
            let _ = writeln!(text, "\n[{title}] {}", Reason::of(counts).sentence());
            part(&mut text, counts);
        }
        text.replace('\n', "\r\n")
    }
}

fn name(step: usize) -> String {
    format!("キーボード{}", step + 1)
}

fn share(counts: &Counts, part: u32) -> f64 {
    f64::from(part) / f64::from(counts.of(Cell::Strokes).max(1))
}

fn percent(share: f64) -> String {
    // Down, so that 99.96 % does not look like all.
    format!("{:.1}%", (share * 1_000.0).floor() / 10.0)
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

fn part(text: &mut String, c: &Counts) {
    let lines = [
        ("hookが呼ばれた", Cell::Called),
        ("  そのうち、ソフトが送ったキー", Cell::Injected),
        ("  そのうち、使える番号がない", Cell::Unusable),
        ("  忙しくて数えなかった", Cell::Busy),
        ("  遅れたので待たせなかった", Cell::NotHeld),
        ("Raw Inputが届いた", Cell::Raw),
        ("  そのうち、キーボードの番号がない", Cell::Nameless),
        ("調べた回数(押すと離すで2回)", Cell::Strokes),
        ("  30ミリ秒たっても分からない", Cell::Never),
    ];
    for (name, cell) in lines {
        let _ = writeln!(text, "{name}: {}", c.of(cell));
    }
    let _ = writeln!(text, "  両方で合った: {}", c.matched());
    let _ = writeln!(
        text,
        "  5ミリ秒以内にキーボードが分かった: {}",
        c.known_within(IN_TIME)
    );
    if c.named() > 0 {
        text.push_str("どのキーボードからか:");
        for at in 0..KEYBOARDS {
            let more = if at + 1 == KEYBOARDS { "以降" } else { "" };
            let _ = write!(text, " {}番目{more}={}", at + 1, c.of(Cell::RawOf(at)));
        }
        text.push('\n');
    }
    if c.matched() > 0 {
        text.push_str("分かるまでの時間(ミリ秒。マイナスは先に分かっていた):\n");
    }
    let mut from = None;
    for at in 0..=EDGES.len() {
        let to = EDGES.get(at).copied();
        let count = c.of(Cell::Delay(at));
        if count > 0 {
            let ms = |us: Option<i64>| us.map_or(String::new(), |us| (us as f64 / 1e3).to_string());
            let _ = writeln!(text, "  {} ~ {}: {count}", ms(from), ms(to));
        }
        from = to;
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    /// Per keyboard: strokes known within 5 ms, known later, never known.
    fn outcome(steps: [[u32; 3]; 2]) -> Outcome {
        let mut o = Outcome {
            keyboards: [Some(0), Some(1)],
            ..Outcome::default()
        };
        for (k, [soon, late, never]) in steps.into_iter().enumerate() {
            let all = soon + late + never;
            for (cell, n) in [
                (Cell::Called, all),
                (Cell::Strokes, all),
                (Cell::Never, never),
                (Cell::Raw, soon + late),
                (Cell::RawOf(k), soon + late),
                (Cell::delay(0, 4_000), soon),
                (Cell::delay(0, 12_000), late),
            ] {
                o.counts[STEPS + k].0[cell.place()] = n;
            }
        }
        o
    }

    #[test]
    fn the_verdict_follows_the_counts_of_the_worse_keyboard() {
        let of = |a, b| outcome([a, b]).verdict();
        assert_eq!(of([1000, 0, 0], [999, 1, 0]), Verdict::InTime);
        assert_eq!(of([1000, 0, 0], [998, 2, 0]), Verdict::Unclear);
        assert_eq!(of([1000, 0, 0], [5, 95, 0]), Verdict::TooLate);
        assert_eq!(of([1000, 0, 0], [6, 94, 0]), Verdict::Unclear);
        assert_eq!(of([0, 200, 0], [0, 99, 0]), Verdict::TooFew);
    }

    #[test]
    fn a_slow_pc_is_named_instead_of_too_few() {
        let mut o = outcome([[0, 200, 0], [0, 200, 0]]);
        for (cell, n) in [(Cell::Strokes, 3), (Cell::NotHeld, 197)] {
            o.counts[STEPS].0[cell.place()] = n;
        }
        assert_eq!(o.verdict(), Verdict::Slow);
        assert!(o.sentence().contains("PCが遅れた"));
        o.counts[STEPS].0[Cell::NotHeld.place()] = 9;
        assert_eq!(o.verdict(), Verdict::TooFew);
    }

    /// Keys another program eats are no proof that a driver is needed.
    #[test]
    fn missing_raw_input_is_not_taken_for_late() {
        let o = outcome([[0, 40, 160], [0, 40, 160]]);
        assert_eq!(o.verdict(), Verdict::Disturbed);
    }

    #[test]
    fn a_step_on_the_other_keyboard_does_not_count() {
        let mut o = outcome([[0, 200, 0], [0, 200, 0]]);
        o.keyboards = [Some(1), Some(0)];
        assert_eq!(o.verdict(), Verdict::WrongKeyboard(0));
    }

    /// The counts of the first run on a real PC: two keyboards, no hook.
    #[test]
    fn a_silent_hook_is_named_instead_of_too_few() {
        let mut o = outcome([[0, 0, 0], [0, 0, 0]]);
        for k in 0..2 {
            o.counts[STEPS + k].0[Cell::Raw.place()] = 300;
            o.counts[STEPS + k].0[Cell::RawOf(k).place()] = 300;
        }
        assert_eq!(o.verdict(), Verdict::Missing(0, Reason::HookSilent));
        let text = o.text(true);
        assert!(text.contains("hookが一度も呼ばれませんでした"));
        assert!(!text.contains("少なすぎ"));
    }

    #[test]
    fn unclear_gives_the_share_and_a_reason() {
        let text = outcome([[1000, 0, 0], [955, 45, 0]]).sentence();
        assert!(text.contains("1は100.0%、2は95.5%"), "{text}");
        assert!(text.contains("ときどき遅れる"), "{text}");
        let text = outcome([[1000, 0, 0], [900, 20, 80]]).sentence();
        assert!(text.contains("出てこないキー"), "{text}");
    }
}
