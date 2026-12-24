//! Leads through the measurement and says in Japanese what to do. Knows the
//! time and how many keys were counted, never a key.

use crate::step::{Step, Who, STEPS};
use crate::Micros;

const SECOND: Micros = 1_000_000;

/// The program ends this long after its start, whatever happens. Nothing can
/// change it while the program runs.
pub const HARD_LIMIT: Micros = 5 * 60 * SECOND;

/// Time to read what comes next. Keys are not counted then, so the last keys
/// of one step cannot fall into the next.
const READ: Micros = 5 * SECOND;
/// Without any key for so long, the step is passed over.
const NO_KEY: Micros = 25 * SECOND;

/// All steps together fit into the time, with a minute to read the first page.
#[allow(clippy::indexing_slicing)]
const _: () = {
    let mut longest = 60 * SECOND;
    let mut at = 0;
    while at < STEPS.len() {
        longest += READ + NO_KEY + STEPS[at].seconds * SECOND;
        at += 1;
    }
    assert!(longest <= HARD_LIMIT);
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Start,
    Read {
        step: usize,
        since: Micros,
    },
    Type {
        step: usize,
        since: Micros,
        first: Option<Micros>,
    },
    /// All steps are over.
    Done,
    Stopped,
    /// Windows refused something.
    Failed,
}

/// What the window shows. `next` is empty where that button makes no sense.
#[derive(Debug, PartialEq, Eq)]
pub struct Screen {
    pub title: String,
    pub body: String,
    pub count: String,
    pub clock: String,
    pub next: &'static str,
    pub stop: &'static str,
}

pub struct Guide {
    page: Page,
}

impl Default for Guide {
    fn default() -> Self {
        Self { page: Page::Start }
    }
}

impl Guide {
    #[must_use]
    pub fn page(&self) -> Page {
        self.page
    }

    /// The step whose keys are counted now.
    #[must_use]
    pub fn step(&self) -> Option<usize> {
        match self.page {
            Page::Type { step, .. } => Some(step),
            _ => None,
        }
    }

    /// Whether the hook is needed on this page.
    #[must_use]
    pub fn measures(&self) -> bool {
        matches!(self.page, Page::Read { .. } | Page::Type { .. })
    }

    /// `strokes`: counted so far in the step of this page.
    pub fn tick(&mut self, now: Micros, strokes: u32) {
        let over = |since: Micros, time: Micros| now.saturating_sub(since) >= time;
        match self.page {
            Page::Read { step, since } if over(since, READ) => {
                self.page = Page::Type {
                    step,
                    since: now,
                    first: None,
                };
            }
            Page::Type {
                step,
                since,
                first: None,
            } => {
                if strokes > 0 {
                    self.page = Page::Type {
                        step,
                        since,
                        first: Some(now),
                    };
                } else if over(since, NO_KEY) {
                    self.turn_to(step + 1, now);
                }
            }
            Page::Type {
                step,
                first: Some(first),
                ..
            } if over(first, typing_time(step)) => self.turn_to(step + 1, now),
            _ => {}
        }
    }

    /// The button "next".
    pub fn next(&mut self, now: Micros) {
        match self.page {
            Page::Start => self.turn_to(0, now),
            Page::Read { step, .. } | Page::Type { step, .. } => self.turn_to(step + 1, now),
            Page::Done | Page::Stopped | Page::Failed => {}
        }
    }

    /// The stop button and the way out by keys.
    pub fn stop(&mut self) {
        self.page = Page::Stopped;
    }

    pub fn fail(&mut self) {
        self.page = Page::Failed;
    }

    fn turn_to(&mut self, step: usize, now: Micros) {
        self.page = if step < STEPS.len() {
            Page::Read { step, since: now }
        } else {
            Page::Done
        };
    }

    /// `result` is what to say at the end, or why it failed.
    #[must_use]
    pub fn screen(&self, now: Micros, strokes: u32, result: &str) -> Screen {
        let left = HARD_LIMIT.saturating_sub(now).div_ceil(SECOND);
        let clock = format!("あと {}分{:02}秒で必ず終わります", left / 60, left % 60);
        let (title, body, count, next, stop) = match self.page {
            Page::Start => (
                "キーボードの測定".to_owned(),
                START.to_owned(),
                String::new(),
                "はじめる",
                "止める",
            ),
            Page::Read { step, since } => (
                title(step),
                task(step),
                format!(
                    "手を止めて読んでください。{}秒後に始まります",
                    left_of(READ, since, now)
                ),
                "とばす",
                "止める",
            ),
            Page::Type { step, first, .. } => (
                title(step),
                task(step),
                match first {
                    None => "いま打ってください".to_owned(),
                    Some(first) => format!(
                        "記録した回数 {strokes}    あと {}秒",
                        left_of(typing_time(step), first, now)
                    ),
                },
                "とばす",
                "止める",
            ),
            Page::Done => (
                "測定が終わりました".to_owned(),
                result.to_owned(),
                "キーボードはもう見ていません".to_owned(),
                "",
                "閉じる",
            ),
            Page::Failed => (
                "測れませんでした".to_owned(),
                result.to_owned(),
                "キーボードはもう見ていません".to_owned(),
                "",
                "閉じる",
            ),
            Page::Stopped => (
                "止めました".to_owned(),
                STOPPED.to_owned(),
                "キーボードはもう見ていません".to_owned(),
                "",
                "閉じる",
            ),
        };
        Screen {
            title,
            body,
            count,
            clock,
            next,
            stop,
        }
    }
}

fn typing_time(step: usize) -> Micros {
    STEPS.get(step).map_or(0, |s| s.seconds * SECOND)
}

fn left_of(time: Micros, since: Micros, now: Micros) -> Micros {
    (since + time).saturating_sub(now).div_ceil(SECOND)
}

const START: &str = "\
どのキーボードで打ったかが、間に合うように分かるかを測ります(約1分)。
いつでも止められます:「止める」、右上の×、左右のCtrl+Esc

記録するもの:回数、時間のずれ、キーボードの番号(1、2)とつなぎ方(USBなど)
記録しないもの:どのキーか、打った文字、キーボードの製造番号
通信はしません。設定も変えません。

・打つのは A から Z の文字キーだけ。Windows、Ctrl、Alt、Enter、Delete は
  押さないでください。押すと、ほかの窓が動くことがあります。
・この窓に打ちます。回数だけが増えます。ほかの窓が出たら手を止めます。
・測る間は、止める合図(Ctrl+Esc)のため、ほかの窓のキーも見ます。残しません。
・キーボードを2台つないでから「はじめる」を押してください。";

const STOPPED: &str = "\
途中で止めました。結果のファイルは作っていません。
パソコンの設定は何も変わっていません。

もう一度測るときは、この窓を閉じて、はじめからやり直してください。";

fn title(step: usize) -> String {
    let who = match STEPS.get(step).map(|s| s.who) {
        Some(Who::First) => "キーボード1",
        _ => "キーボード2",
    };
    format!("{} / {}  {who}で打つ", step + 1, STEPS.len())
}

fn task(step: usize) -> String {
    let Some(Step { who, seconds }) = STEPS.get(step) else {
        return String::new();
    };
    let which = match who {
        Who::First => "キーボード1(ふだん使うほう)だけで",
        Who::Second => "キーボード2(もう1台)だけで",
    };
    format!(
        "{which}、{seconds}秒間打ってください。\n\
         打つのは A から Z の文字キーだけです。でたらめでかまいません。\n\
         Windows、Ctrl、Alt、Enter、Delete は押さないでください。文字は出ません。\n\n\
         この間だけ、キーを1つずつ約0.01秒まで待たせて調べます。少し重くても正常です。\n\n\
         ほかの窓が前に出たら手を止めて、この窓を1回クリックしてください。\n\
         2台目がないときは「とばす」を押してください。"
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    /// Goes on in steps of 100 ms, as the window does.
    fn run(guide: &mut Guide, from: Micros, to: Micros, strokes: u32) {
        for now in (from..=to).step_by(100_000) {
            guide.tick(now, strokes);
        }
    }

    #[test]
    fn a_step_counts_only_after_the_time_to_read() {
        let mut guide = Guide::default();
        assert!(!guide.measures());
        guide.next(0);
        run(&mut guide, 0, READ - 100_000, 5);
        assert_eq!((guide.step(), guide.measures()), (None, true));
        guide.tick(READ, 0);
        assert_eq!(guide.step(), Some(0));
    }

    #[test]
    fn the_time_to_type_begins_with_the_first_key() {
        let mut guide = Guide::default();
        guide.next(0);
        run(&mut guide, 0, READ + 20 * SECOND, 0);
        assert_eq!(guide.step(), Some(0));
        let first = READ + 20 * SECOND + 100_000;
        run(&mut guide, first, first + 19 * SECOND, 3);
        assert_eq!(guide.step(), Some(0));
        guide.tick(first + 20 * SECOND, 3);
        assert!(matches!(guide.page(), Page::Read { step: 1, .. }));
    }

    #[test]
    fn it_ends_by_itself_without_any_key() {
        let mut guide = Guide::default();
        guide.next(0);
        run(&mut guide, 0, HARD_LIMIT, 0);
        assert_eq!(guide.page(), Page::Done);
        assert!(!guide.measures());
    }

    #[test]
    fn stopping_works_on_every_page_and_is_final() {
        for presses in 0..=STEPS.len() {
            let mut guide = Guide::default();
            (0..presses).for_each(|_| guide.next(0));
            guide.stop();
            guide.next(1);
            guide.tick(HARD_LIMIT, 9);
            assert_eq!(guide.page(), Page::Stopped);
            assert!(!guide.measures());
        }
    }

    /// The window does not wrap or scroll: a longer text would be cut off.
    /// A line has 704 of its 760 dots, a narrow letter about 9.
    #[test]
    fn every_page_fits_into_the_window() {
        let wide = |c: char| if c.is_ascii() { 1 } else { 2 };
        for body in [START, STOPPED, &task(0), &task(1)] {
            assert!(body.lines().count() <= 12, "{body}");
            for line in body.lines() {
                assert!(line.chars().map(wide).sum::<usize>() <= 704 / 9, "{line}");
            }
        }
    }

    #[test]
    fn the_window_says_how_long_it_lives() {
        let clock = |now| Guide::default().screen(now, 0, "").clock;
        assert!(clock(0).contains("5分00秒"));
        assert!(clock(HARD_LIMIT - 61 * SECOND).contains("1分01秒"));
        assert!(clock(HARD_LIMIT + 1).contains("0分00秒"));
    }
}
