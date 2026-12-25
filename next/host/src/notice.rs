//! What keyrx itself tells the user on the screen about a recording.
//!
//! Any program can ask for one and give a false reason in its own window
//! ("hold Enter and Space to go on"). This message comes from the service, so
//! it names the program and says what the two keys do. The backend shows it; it
//! can take its time, so that happens on a thread of its own.

use std::sync::mpsc::{channel, Sender};

/// A message as the desktop shows it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Text {
    pub title: String,
    pub body: String,
    /// It means nothing any more after this time.
    pub seconds: u32,
}

/// Shows a message in the place of the last one, or takes that away (`None`).
/// May wait. `false`: it could not be shown.
pub type Show = Box<dyn FnMut(Option<&Text>) -> bool + Send>;

/// How a backend begins to show messages.
pub type Showing = fn() -> Show;

/// For a system that cannot show any.
#[must_use]
pub fn nowhere() -> Show {
    Box::new(|_| false)
}

/// What is going on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Notice<'a> {
    Asks { program: &'a str, japanese: bool },
    Records { program: &'a str, japanese: bool },
}

impl Notice<'_> {
    #[must_use]
    pub fn text(self) -> Text {
        let (title, body) = match self {
            Self::Asks {
                program,
                japanese: false,
            } => (
                "Record what you type?".into(),
                format!(
                    "The program {program} wants to read what you type. Holding Enter and Space \
                     together for one second ALLOWS it, whatever another window says. If you do \
                     not want it, do not hold them."
                ),
            ),
            Self::Asks { program, .. } => (
                "入力の記録を許可しますか？".into(),
                format!(
                    "プログラム {program} が、入力内容を読み取ろうとしています。Enter と Space \
                     を同時に 1 秒押し続けると、他の画面の説明にかかわらず「許可」になります。\
                     許可しない場合は押し続けないでください。"
                ),
            ),
            Self::Records {
                program,
                japanese: false,
            } => (
                "keyrx is recording what you type".into(),
                format!(
                    "The program {program} can read the last two minutes of it, for ten minutes \
                     at most. The Pause key stops it now."
                ),
            ),
            Self::Records { program, .. } => (
                "keyrx が入力を記録しています".into(),
                format!(
                    "プログラム {program} が直近 2 分の入力を読み取れます（最長 10 分間）。\
                     Pause キーですぐに停止できます。"
                ),
            ),
        };
        let seconds = match self {
            Self::Asks { .. } => 15,
            Self::Records { .. } => 600,
        };
        Text {
            title,
            body,
            seconds,
        }
    }
}

/// Gives messages to the thread that shows them.
#[derive(Default)]
pub struct Notices {
    to: Option<Sender<(u64, Option<Text>)>>,
    latest: u64,
}

impl Notices {
    /// `told` learns of every message, by its number, whether it could be
    /// shown.
    ///
    /// # Errors
    ///
    /// When the system gives no thread for it.
    pub fn start(
        showing: Showing,
        told: impl Fn(u64, bool) + Send + 'static,
    ) -> std::io::Result<Self> {
        let (give, texts) = channel::<(u64, Option<Text>)>();
        std::thread::Builder::new().spawn(move || {
            let mut show = showing();
            for (number, text) in texts {
                let shown = show(text.as_ref());
                if text.is_some() {
                    told(number, shown);
                }
            }
        })?;
        Ok(Self {
            to: Some(give),
            latest: 0,
        })
    }

    /// `false` if nobody will show it or say anything about it.
    pub fn show(&mut self, notice: Option<Notice>) -> bool {
        self.latest += 1;
        let text = (self.latest, notice.map(Notice::text));
        self.to.as_ref().is_some_and(|to| to.send(text).is_ok())
    }

    #[must_use]
    pub fn is_latest(&self, number: u64) -> bool {
        self.latest == number
    }
}
