//! What the status of the service looks like.

use keyrx_host::protocol::{Mode, Status};

use crate::picture::Look;
use crate::words::{Entry, Words};

pub const YAMY: &str = "yamy";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct View {
    pub look: Look,
    /// Below the mouse, and the first line of the menu.
    pub text: String,
    /// The first thing to do in the menu.
    pub first: Option<Entry>,
}

/// `None`: no service answers; `gave_up` if it is not started again by itself.
#[must_use]
pub fn view(status: Option<&Status>, gave_up: bool, words: Words) -> View {
    let Some(status) = status else {
        let (look, text, first) = if gave_up {
            let text = words.pick("it has ended", "終わってしまいました");
            (Look::Trouble, text, Some(Entry::Resume))
        } else {
            let text = words.pick("it is starting", "始めています");
            (Look::Off, text, None)
        };
        let text = format!("keyrx: {text}");
        return View { look, text, first };
    };
    let others = status.other_remappers.join(", ");
    let (look, text, first) = match status.mode {
        Mode::Remapping if status.stuck_keys.is_empty() => {
            let text = words.pick("on", "動作中").to_owned();
            (Look::On, text, Some(Entry::Pause))
        }
        Mode::Remapping => {
            let keys = status.stuck_keys.join(", ");
            let help = words.pick("press and release once: ", "一度押して離してください: ");
            (Look::Trouble, format!("{help}{keys}"), Some(Entry::Pause))
        }
        Mode::Paused | Mode::PlainKeys => {
            let text = words.pick("paused, plain keyboard", "一時停止中 (普通のキーボード)");
            (Look::Off, text.to_owned(), Some(Entry::Resume))
        }
        Mode::Emergency => {
            let text = words.pick("off by the emergency keys", "緊急停止中 (普通のキーボード)");
            (Look::Off, text.to_owned(), Some(Entry::Resume))
        }
        Mode::NoProfile => {
            let text = words.pick("no settings yet", "設定がまだありません");
            (Look::Trouble, text.to_owned(), None)
        }
        Mode::PassThrough => {
            let text = words.pick("off after crashes", "異常終了が続いたため停止中");
            (Look::Trouble, text.to_owned(), Some(Entry::Resume))
        }
        Mode::StandingBy => {
            let text = words.pick("waits while this runs: ", "待機中。動いているもの: ");
            let yamy = status.other_remappers.iter().any(|other| other == YAMY);
            (
                Look::Off,
                format!("{text}{others}"),
                yamy.then_some(Entry::EndYamy),
            )
        }
    };
    let text = format!("keyrx: {text}");
    View { look, text, first }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::panic)]
    use super::*;

    const ENGLISH: Words = Words { japanese: false };

    fn status(mode: &str, more: &str) -> Status {
        let text = format!(
            r#"{{"version":"1","mode":"{mode}","profile":null,"running":null,"trial_seconds_left":null,
            "keyboards_held":0,"layers_on":[],"recording":false,"record_seconds_left":null,
            "session":"present","crashes_in_a_row":0,"notes":[]{more}}}"#
        );
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"))
    }

    #[test]
    fn every_state_says_whether_the_rules_work_and_what_helps() {
        let see = |mode, more| view(Some(&status(mode, more)), false, ENGLISH);
        let on = see("remapping", "");
        assert_eq!((on.look, on.first), (Look::On, Some(Entry::Pause)));
        for (mode, look) in [
            ("paused", Look::Off),
            ("emergency", Look::Off),
            ("pass_through", Look::Trouble),
        ] {
            let seen = see(mode, "");
            assert_eq!(
                (seen.look, seen.first),
                (look, Some(Entry::Resume)),
                "{mode}"
            );
        }
        let stuck = see("remapping", r#","stuck_keys":["LCtrl"]"#);
        assert_eq!(stuck.look, Look::Trouble);
        assert!(stuck.text.contains("LCtrl"));
    }

    #[test]
    fn only_yamy_can_be_ended_from_the_menu() {
        let beside = |names| {
            let more = format!(r#","other_remappers":{names}"#);
            view(Some(&status("standing_by", &more)), false, ENGLISH)
        };
        assert_eq!(
            beside(r#"["AutoHotkey","yamy"]"#).first,
            Some(Entry::EndYamy)
        );
        let other = beside(r#"["AutoHotkey"]"#);
        assert_eq!(other.first, None);
        assert!(other.text.ends_with("AutoHotkey"));
    }

    #[test]
    fn a_service_that_is_gone_is_no_working_service() {
        let gone = view(None, true, ENGLISH);
        assert_eq!(
            (gone.look, gone.first),
            (Look::Trouble, Some(Entry::Resume))
        );
        assert_eq!(view(None, false, ENGLISH).look, Look::Off);
    }
}
