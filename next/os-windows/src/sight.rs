//! Whether keys are seen at all, and whether the person is there.
//!
//! Windows does not call the hook on the lock screen, while it asks for the
//! rights of an administrator, and while a window of an administrator is in
//! front. Keys can go up there without anybody telling.

use keyrx_host::session::Presence;

/// What Windows tells.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum News {
    /// `None`: Windows does not say.
    Locked(Option<bool>),
    /// This session has the screen, or another user does.
    Connected(bool),
    Asleep(bool),
    /// The desktop with the windows is there, not the one of the lock screen or
    /// of a question for rights.
    Desktop(bool),
    /// The window in front belongs to an administrator, and keyrx does not.
    Elevated(bool),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sight {
    locked: Option<bool>,
    connected: bool,
    asleep: bool,
    desktop: bool,
    elevated: bool,
}

impl Default for Sight {
    fn default() -> Self {
        Self {
            locked: None,
            connected: true,
            asleep: false,
            desktop: true,
            elevated: false,
        }
    }
}

impl Sight {
    /// Whether anything changed: releases may have been missed then.
    pub fn hear(&mut self, news: News) -> bool {
        let before = *self;
        match news {
            News::Locked(on) => self.locked = on,
            News::Connected(on) => self.connected = on,
            News::Asleep(on) => self.asleep = on,
            News::Desktop(on) => self.desktop = on,
            News::Elevated(on) => self.elevated = on,
        }
        *self != before
    }

    /// Windows drops what is sent, and does not say so.
    #[must_use]
    pub fn is_blind(&self) -> bool {
        self.elevated
    }

    /// Recording is allowed only while the person is there. A question for
    /// rights does not send them away.
    #[must_use]
    pub fn presence(&self) -> Presence {
        match self.locked {
            _ if !self.connected || self.asleep => Presence::Away,
            Some(true) => Presence::Away,
            Some(false) => Presence::Present,
            None => Presence::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_person_is_there_only_with_an_open_screen() {
        let mut sight = Sight::default();
        assert_eq!(sight.presence(), Presence::Unknown);
        sight.hear(News::Locked(Some(false)));
        assert_eq!(sight.presence(), Presence::Present);
        for (away, back) in [
            (News::Locked(Some(true)), News::Locked(Some(false))),
            (News::Connected(false), News::Connected(true)),
            (News::Asleep(true), News::Asleep(false)),
        ] {
            assert!(sight.hear(away));
            assert_eq!(sight.presence(), Presence::Away, "{away:?}");
            assert!(sight.hear(back));
            assert_eq!(sight.presence(), Presence::Present, "{back:?}");
        }
    }

    #[test]
    fn a_question_for_rights_hides_keys_but_not_the_person() {
        let mut sight = Sight::default();
        sight.hear(News::Locked(Some(false)));
        assert!(sight.hear(News::Desktop(false)));
        assert!(!sight.hear(News::Desktop(false)), "nothing new");
        assert_eq!(sight.presence(), Presence::Present);
        assert!(sight.hear(News::Desktop(true)));
        assert!(!sight.is_blind());
        assert!(sight.hear(News::Elevated(true)) && sight.is_blind());
    }
}
