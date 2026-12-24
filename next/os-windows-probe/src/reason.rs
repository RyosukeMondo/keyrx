//! Why a view is missing, read from the counts and said in Japanese.

use crate::counts::{Cell, Counts, KEYBOARDS};

/// Strokes that show that a view works: three keys, down and up.
pub const NEED: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Both views count keys of a keyboard.
    Works,
    Nothing,
    HookSilent,
    OnlyInjected,
    Unusable,
    Busy,
    RawSilent,
    Nameless,
    /// Both views count, but no stroke of one fits one of the other.
    Apart,
}

impl Reason {
    #[must_use]
    pub fn of(c: &Counts) -> Self {
        match () {
            () if c.of(Cell::Called) == 0 && c.of(Cell::Raw) == 0 => Self::Nothing,
            () if c.of(Cell::Called) == 0 => Self::HookSilent,
            () if c.of(Cell::Called) == c.of(Cell::Injected) => Self::OnlyInjected,
            () if c.physical() == 0 => Self::Unusable,
            () if c.of(Cell::Raw) == 0 => Self::RawSilent,
            () if c.named() == 0 => Self::Nameless,
            () if c.of(Cell::Strokes) == 0 && c.of(Cell::Busy) > 0 => Self::Busy,
            () if c.matched() == 0 && c.of(Cell::Never) >= NEED => Self::Apart,
            () => Self::Works,
        }
    }

    /// What happened.
    #[must_use]
    pub fn sentence(self) -> &'static str {
        match self {
            Self::Works => "キーは、hookにもRaw Inputにも届いています。",
            Self::Nothing => "キーが、hookにもRaw Inputにも1つも届きませんでした。",
            Self::HookSilent => "キーは届いたが(Raw Input)、hookが一度も呼ばれませんでした。",
            Self::OnlyInjected => "ほかのソフトが打ち直したキーだけが、hookに届きました。",
            Self::Unusable => "hookに届いたキーに、使える番号がありませんでした。",
            Self::Busy => "PCが忙しく、hookに届いたキーを数えられませんでした。",
            Self::RawSilent => "キーはhookに届いたが、Raw Inputには1つも届きませんでした。",
            Self::Nameless => "キーは届いたが、Raw Inputがキーボードの番号を言いませんでした。",
            Self::Apart => "hookとRaw Inputの両方に届いたが、同じキーとして合いませんでした。",
        }
    }

    /// What to do about it. At most two lines.
    #[must_use]
    pub fn advice(self) -> &'static str {
        match self {
            Self::Works => "もう少し打ってください。",
            Self::Nothing => {
                "この窓の白いところを1回クリックしてから、文字キーを打ってください。\n\
                 キーボードがつながっているかも見てください。"
            }
            Self::HookSilent => {
                "キーを変えるソフトや、キー入力を守るソフトがあれば終わらせてください。\n\
                 なければ「記録を保存」を押してください。それで原因を調べます。"
            }
            Self::OnlyInjected | Self::Nameless | Self::RawSilent | Self::Apart => {
                "キーを変えるソフト(yamyなど)が動いていれば、終わらせてください。\n\
                 遠隔操作中なら、PCの前でキーボードを直接打ってください。"
            }
            Self::Unusable => "A から Z の文字キーを打ってください。",
            Self::Busy => "ほかの重いソフトを閉じて、もう一度確かめてください。",
        }
    }
}

/// The keyboard both views count keys of, other than `not`.
#[must_use]
pub fn works(counts: &Counts, not: Option<usize>) -> Option<usize> {
    (0..KEYBOARDS).find(|k| {
        let of_it = counts.of(Cell::RawOf(*k));
        // Strokes of the hook do not say from where: take off all others.
        let others = counts.named().saturating_sub(of_it);
        Some(*k) != not && of_it >= NEED && counts.physical() >= others + NEED
    })
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn counts(cells: &[(Cell, u32)]) -> Counts {
        let mut counts = Counts::default();
        for (cell, n) in cells {
            counts.0[cell.place()] = *n;
        }
        counts
    }

    #[test]
    fn every_missing_view_has_its_reason() {
        use Cell::*;
        let cases: [(&[(Cell, u32)], Reason); 9] = [
            (&[], Reason::Nothing),
            (&[(Raw, 9), (RawOf(0), 9)], Reason::HookSilent),
            (
                &[(Called, 9), (Injected, 9), (Raw, 9), (Nameless, 9)],
                Reason::OnlyInjected,
            ),
            (
                &[(Called, 9), (Injected, 5), (Unusable, 4)],
                Reason::Unusable,
            ),
            (&[(Called, 9), (Strokes, 9)], Reason::RawSilent),
            (
                &[(Called, 9), (Strokes, 9), (Raw, 9), (Nameless, 9)],
                Reason::Nameless,
            ),
            (
                &[(Called, 9), (Busy, 9), (Raw, 9), (RawOf(0), 9)],
                Reason::Busy,
            ),
            (
                &[
                    (Called, 9),
                    (Strokes, 9),
                    (Never, 9),
                    (Raw, 9),
                    (RawOf(0), 9),
                ],
                Reason::Apart,
            ),
            (
                &[
                    (Called, 9),
                    (Strokes, 9),
                    (Delay(9), 9),
                    (Raw, 9),
                    (RawOf(0), 9),
                ],
                Reason::Works,
            ),
        ];
        for (cells, reason) in cases {
            assert_eq!(Reason::of(&counts(cells)), reason);
        }
    }

    #[test]
    fn a_keyboard_works_only_if_both_views_count_it() {
        use Cell::*;
        let raw_only = counts(&[(Raw, 9), (RawOf(0), 9)]);
        assert_eq!(works(&raw_only, None), None);
        let injected = counts(&[(Called, 9), (Injected, 9), (Raw, 9), (RawOf(0), 9)]);
        assert_eq!(works(&injected, None), None);
        let both = counts(&[(Called, 6), (Raw, 6), (RawOf(0), 6)]);
        assert_eq!(works(&both, None), Some(0));
        assert_eq!(works(&both, Some(0)), None, "the same keyboard again");
        // The hook counts the first keyboard, but the second only raw.
        let second_raw_only = counts(&[(Called, 9), (Raw, 18), (RawOf(0), 9), (RawOf(1), 9)]);
        assert_eq!(works(&second_raw_only, Some(0)), None);
    }
}
