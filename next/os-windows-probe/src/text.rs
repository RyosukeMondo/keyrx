//! What the window says, in Japanese.

use crate::counts::Cell;
use crate::guide::{strokes, Guide, Page, View, ENOUGH, HARD_LIMIT, READ, SECOND, STEPS, TYPE};
use crate::reason::Reason;
use crate::Micros;

/// What the window shows. A button without a text is hidden.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Screen {
    pub title: String,
    pub body: String,
    pub count: String,
    pub clock: String,
    pub next: &'static str,
    pub save: &'static str,
    pub stop: &'static str,
}

const NOT_WATCHING: &str = "キーボードはもう見ていません";
const NOT_IN_FRONT: &str = "この窓が前にありません。窓を1回クリックしてください";

/// `said`: the result, or why it failed. `saved`: where the record was saved.
#[must_use]
pub fn screen(guide: &Guide, view: &View, now: Micros, said: &str, saved: &str) -> Screen {
    let left = HARD_LIMIT.saturating_sub(now).div_ceil(SECOND);
    let mut screen = match guide.page() {
        Page::Start if guide.asks_to_end(view) => Screen {
            title: "先に終わらせるソフトがあります".to_owned(),
            body: end_first(&view.remappers),
            count: "終わると、自動で次へ進みます".to_owned(),
            next: "このまま進む",
            ..Screen::default()
        },
        Page::Start => Screen {
            title: "キーボードの測定".to_owned(),
            body: START.to_owned(),
            next: "次へ",
            ..Screen::default()
        },
        Page::Check { step, .. } => check(guide, view, step, now),
        Page::Ready => Screen {
            title: "2台とも確認できました".to_owned(),
            body: READY.to_owned(),
            count: "準備ができました".to_owned(),
            next: "はじめる",
            ..Screen::default()
        },
        Page::Read { step, since } => Screen {
            title: title(step),
            body: task(step),
            count: format!(
                "手を止めて読んでください。{}秒後に始まります",
                left_of(READ, since, now)
            ),
            next: "とばす",
            ..Screen::default()
        },
        Page::Type { step, first, .. } => Screen {
            title: title(step),
            body: task(step),
            count: typing(view, step, first, now),
            next: "とばす",
            ..Screen::default()
        },
        Page::Done => over("測定が終わりました", said.to_owned() + &again(guide)),
        Page::Failed => Screen {
            save: "記録を保存",
            ..over("測れませんでした", said.to_owned())
        },
        Page::Stopped => over("止めました", stopped(guide, saved)),
    };
    if !saved.is_empty() && !screen.save.is_empty() {
        screen.save = "";
        screen.count = format!("保存しました: {saved}");
    }
    if screen.stop.is_empty() {
        screen.stop = "止める";
    }
    screen.clock = format!("あと {}分{:02}秒で必ず終わります", left / 60, left % 60);
    screen
}

fn over(title: &str, body: String) -> Screen {
    Screen {
        title: title.to_owned(),
        body,
        count: NOT_WATCHING.to_owned(),
        stop: "閉じる",
        ..Screen::default()
    }
}

fn check(guide: &Guide, view: &View, step: usize, now: Micros) -> Screen {
    let counts = view.counts.get(step).copied().unwrap_or_default();
    let which = ["キーボード1(ふだん使うほう)", "キーボード2(もう1台)"];
    let which = which.get(step).copied().unwrap_or_default();
    let title = format!("届くかの確認 {} / {STEPS}", step + 1);
    let mut body = format!(
        "{which}で、文字キーをゆっくり10回ほど打ってください。\n\
         A から Z だけです。文字は出ません。届くと、自動で次へ進みます。\n"
    );
    let count = match view.front {
        false => NOT_IN_FRONT.to_owned(),
        true => format!(
            "届いた回数   hook {}   Raw Input {}",
            counts.physical(),
            counts.named()
        ),
    };
    if !guide.is_late(now) {
        body.push_str("\n10秒たっても届かなければ、理由をここに出します。");
        return Screen {
            title,
            body,
            count,
            ..Screen::default()
        };
    }
    let reason = Reason::of(&counts);
    let [first, _] = guide.keyboards();
    let same = step > 0 && reason == Reason::Works && counts.most_used() == first;
    let (what, advice) = match same {
        true => (
            "1台目と同じキーボードのキーだけが届いています。",
            "もう1台のほうで打ってください。",
        ),
        false => (reason.sentence(), reason.advice()),
    };
    body.push_str(&format!("\n{what}\n\n{advice}\n"));
    if !view.remappers.is_empty() {
        body.push_str(&format!(
            "いま動いています: {}\n",
            view.remappers.join("、")
        ));
    }
    if counts.of(Cell::Injected) > 0 {
        let n = counts.of(Cell::Injected);
        body.push_str(&format!("ソフトが送ったキー: {n}回\n"));
    }
    Screen {
        title,
        body,
        count,
        next: "もう一度確認",
        save: "記録を保存",
        ..Screen::default()
    }
}

fn typing(view: &View, step: usize, first: Option<Micros>, now: Micros) -> String {
    let done = strokes(view, STEPS + step);
    let Some(first) = first.filter(|_| view.front) else {
        let ask = if view.front {
            "いま打ってください"
        } else {
            NOT_IN_FRONT
        };
        return ask.to_owned();
    };
    match left_of(TYPE, first, now) {
        0 => format!("記録した回数 {done}    {ENOUGH}回まで、もう少し"),
        left => format!("記録した回数 {done}    あと {left}秒"),
    }
}

fn left_of(time: Micros, since: Micros, now: Micros) -> Micros {
    (since + time).saturating_sub(now).div_ceil(SECOND)
}

const START: &str = "\
どのキーボードで打ったかが、間に合うように分かるかを測ります(約2分)。
いつでも止められます:「止める」、右上の×、左右のCtrl+Esc

記録するもの:回数、時間のずれ、つなぎ方(USBなど)、キーを変えるソフトの名前
記録しないもの:どのキーか、打った文字、キーボードの製造番号
通信はしません。設定も変えません。

・打つのは A から Z の文字キーだけ。Windows、Ctrl、Alt、Enter、Delete は
  押さないでください。押すと、ほかの窓が動くことがあります。
・この窓に打ちます。回数だけが増えます。ほかの窓が出たら手を止めます。
・測る間は、止める合図(Ctrl+Esc)のため、ほかの窓のキーも見ます。残しません。
・キーボードを2台つないでから「次へ」を押してください。";

const READY: &str = "\
キーは、hookにもRaw Inputにも、2台とも届いています。

これから、1台ずつ20秒打って測ります。
打つのは A から Z の文字キーだけです。

「はじめる」を押してください。";

fn end_first(remappers: &[&str]) -> String {
    let yamy = match remappers.contains(&"yamy") {
        true => "yamyは、画面右下のアイコンを右クリックして「終了」です。\n",
        false => "画面右下のアイコンの右クリックに「終了」があることが多いです。\n",
    };
    format!(
        "キーを変えるソフトが動いています:\n{}\n\n\
         このままだと、正しく測れません。終わらせてください。\n\
         {yamy}このプログラムが勝手に終わらせることはありません。\n\n\
         その間、キーの配置は元に戻ります。測定のあと、もう一度起動してください。\n\
         TeamViewerは、遠隔操作中でなければ終わらせなくてかまいません。\n\
         終わらせられないときは「このまま進む」を押してください。\n\
         そのことは、結果のファイルに書きます。",
        remappers.join("、")
    )
}

fn again(guide: &Guide) -> String {
    match guide.seen().is_empty() {
        true => String::new(),
        false => format!(
            "\n\n終わらせたソフトは、もう起動してかまいません:\n{}",
            guide.seen().join("、")
        ),
    }
}

/// `why`: what went wrong, in one sentence.
#[must_use]
pub fn failed(why: &str) -> String {
    format!(
        "{why}\n\nパソコンの設定は何も変わっていません。\n\
         「記録を保存」を押すと、そこまでの回数を保存します。\n\
         もう一度測るときは、この窓を閉じて、はじめからやり直してください。\n\
         終わらせたソフト(yamyなど)は、もう起動してかまいません。"
    )
}

fn stopped(guide: &Guide, saved: &str) -> String {
    let file = match saved.is_empty() {
        true => "途中で止めました。結果のファイルは作っていません。",
        false => "途中で止めました。保存した記録は残っています。",
    };
    format!(
        "{file}\nパソコンの設定は何も変わっていません。\n\n\
         もう一度測るときは、この窓を閉じて、はじめからやり直してください。{}",
        again(guide)
    )
}

fn title(step: usize) -> String {
    format!("測定 {} / {STEPS}  キーボード{0}で打つ", step + 1)
}

fn task(step: usize) -> String {
    let which = match step {
        0 => "キーボード1(ふだん使うほう)だけで",
        _ => "キーボード2(もう1台)だけで",
    };
    format!(
        "{which}、20秒間打ってください。\n\
         打つのは A から Z の文字キーだけです。でたらめでかまいません。\n\
         Windows、Ctrl、Alt、Enter、Delete は押さないでください。文字は出ません。\n\n\
         この間だけ、キーを1つずつ約0.01秒まで待たせて調べます。少し重くても正常です。\n\n\
         ほかの窓が前に出たら手を止めて、この窓を1回クリックしてください。"
    )
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::counts::{Counts, PHASES};
    use crate::result::{Outcome, Verdict};

    fn width(line: &str) -> usize {
        line.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum()
    }

    /// The window does not wrap or scroll: a longer text would be cut off.
    /// It has room for 12 lines of 704 dots. A narrow letter has about 9 dots
    /// in the text and about 12 in the line of counts.
    fn fits(screen: &Screen) {
        assert!(screen.body.lines().count() <= 12, "{}", screen.body);
        for line in screen.body.lines() {
            assert!(width(line) <= 704 / 9, "{line}");
        }
        assert!(width(&screen.count) <= 704 / 12, "{}", screen.count);
        assert!(width(&screen.title) <= 704 / 14, "{}", screen.title);
        assert!(width(screen.next) <= 250 / 14, "{}", screen.next);
        assert!(width(screen.save) <= 176 / 14, "{}", screen.save);
    }

    fn counts(cells: &[Cell]) -> Counts {
        let mut counts = Counts::default();
        for cell in cells {
            counts.0[cell.place()] = 1999;
        }
        counts
    }

    #[test]
    fn every_page_fits_into_the_window() {
        let all = vec!["yamy", "AutoHotkey", "PowerToysのKeyboard Manager"];
        for remappers in [vec![], vec!["yamy"], all] {
            for front in [true, false] {
                let mut view = View {
                    front,
                    remappers: remappers.clone(),
                    ..View::default()
                };
                every_check(&mut view);
                every_page(&view);
            }
        }
    }

    fn every_check(view: &mut View) {
        use Cell::*;
        let cases: [&[Cell]; 8] = [
            &[],
            &[Raw, RawOf(0)],
            &[Called, Injected, Raw, Nameless],
            &[Called, Unusable],
            &[Called, Busy, Raw, RawOf(0)],
            &[Called, Strokes],
            &[Called, Raw, Nameless],
            &[Called, Strokes, Never, Raw, RawOf(0)],
        ];
        for case in cases {
            let mut guide = Guide::default();
            guide.next(0, view);
            guide.next(0, view);
            view.counts = [counts(case); PHASES];
            for now in [0, 20 * SECOND] {
                for saved in ["", "キーボード測定の記録-99.txt"] {
                    fits(&screen(&guide, view, now, "", saved));
                }
            }
        }
    }

    fn every_page(view: &View) {
        use Cell::*;
        let mut view = view.clone();
        let mut guide = Guide::default();
        fits(&screen(&guide, &view, 0, "", ""));
        guide.next(0, &view);
        fits(&screen(&guide, &view, 0, "", ""));
        guide.next(0, &view);
        view.counts[0] = counts(&[Called, Raw, RawOf(0)]);
        guide.tick(1, &view);
        view.counts[1] = counts(&[Called, Raw, RawOf(0)]);
        // The first keyboard again: said so.
        fits(&screen(&guide, &view, 20 * SECOND, "", ""));
        view.counts[1] = counts(&[Called, Raw, RawOf(1)]);
        guide.tick(2, &view);
        assert_eq!(guide.page(), Page::Ready);
        fits(&screen(&guide, &view, 0, "", ""));
        guide.next(0, &view);
        for now in [0, 5, 6, 30, 31, 70, 71, 100].map(|s| s * SECOND) {
            guide.tick(now, &view);
            fits(&screen(&guide, &view, now, "", ""));
        }
        guide.stop();
        fits(&screen(&guide, &view, 0, "", ""));
    }

    #[test]
    fn every_result_fits_into_the_window() {
        let mut o = Outcome::default();
        assert!(matches!(o.verdict(), Verdict::Missing(..)));
        for (late, never) in [(0, 0), (60, 0), (3000, 0), (0, 60), (0, 3000)] {
            for k in 0..STEPS {
                o.keyboards[k] = Some(k);
                let c = &mut o.counts[STEPS + k].0;
                c[Cell::Called.place()] = 5000;
                c[Cell::Raw.place()] = 5000;
                c[Cell::RawOf(k).place()] = 5000;
                c[Cell::Strokes.place()] = 1000 + late + never;
                c[Cell::delay(0, 0).place()] = 1000;
                c[Cell::delay(0, 9_000).place()] = late;
                c[Cell::Never.place()] = never;
            }
            for line in o.sentence().lines() {
                assert!(width(line) <= 704 / 9, "{line}");
            }
        }
        for c in o.counts.iter_mut().skip(STEPS) {
            c.0[Cell::Strokes.place()] = 0;
            c.0[Cell::NotHeld.place()] = 5000;
        }
        assert_eq!(o.verdict(), Verdict::Slow);
        for line in o.sentence().lines().chain(failed("").lines()) {
            assert!(width(line) <= 704 / 9, "{line}");
        }
    }

    #[test]
    fn the_window_says_how_long_it_lives() {
        let clock = |now| screen(&Guide::default(), &View::default(), now, "", "").clock;
        assert!(clock(0).contains("8分00秒"));
        assert!(clock(HARD_LIMIT - 61 * SECOND).contains("1分01秒"));
        assert!(clock(HARD_LIMIT + 1).contains("0分00秒"));
    }
}
