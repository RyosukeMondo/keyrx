//! What is said on the control socket: one JSON object per line.
//!
//! ```text
//! -> {"v":1,"id":7,"ask":"use","profile":"work"}
//! <- {"v":1,"id":7,"ok":{"is":"trial","profile":"work","seconds":15,"notes":[]}}
//! <- {"v":1,"id":7,"ok":{"is":"trial_ended","profile":"work","kept":false,"because":"time"}}
//! -> {"v":1,"id":8,"ask":"nonsense"}
//! <- {"v":1,"id":0,"error":{"kind":"not_understood","message":"..."}}
//! ```
//!
//! These types are the only definition: the service, the CLI and the app use
//! them. A new field is added so that old programs can ignore it; anything else
//! is a new [`VERSION`].

use serde::{Deserialize, Serialize};

mod fault;
mod off;
mod reason;
mod recorded;
mod status;

pub use crate::load::{Place, Problem};
pub use crate::session::Presence;
pub use fault::{Fault, FaultKind};
pub use off::{AppRulesOff, RulesOff};
pub use reason::{harmless, Reason};
pub use recorded::{Changed, Explained, ExplainedBefore, SavedBefore};
pub use status::{Device, DeviceState, Mode, Running, Status};

pub const VERSION: u32 = 1;

/// A longer line is refused.
pub const LONGEST_LINE: usize = 64 * 1024;

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Request {
    pub v: u32,
    /// Chosen by the client; the replies carry it.
    #[serde(default)]
    pub id: u64,
    #[serde(flatten)]
    pub ask: Ask,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum Ask {
    /// Answers [`Answer::Status`].
    Status,
    /// Answers [`Answer::Devices`].
    Devices,
    /// Answers [`Answer::Profiles`].
    Profiles,
    /// Reads a profile without using it. Answers [`Answer::Checked`].
    Check {
        profile: String,
    },
    /// Tries a profile. Answers [`Answer::Trial`] at once and
    /// [`Answer::TrialEnded`] later. Until then the connection must stay open:
    /// when it closes, the profile before comes back at once.
    Use {
        profile: String,
    },
    /// Keeps the profile on trial, whichever connection asked for it. Answers
    /// [`Answer::Done`].
    Keep,
    /// Ends the trial and goes back. Answers [`Answer::Done`].
    Back,
    /// Answers [`Answer::News`] now and after every change, until the
    /// connection closes.
    News,
    /// The rules that are running. Answers [`Answer::Rules`].
    Rules,
    /// The loaded profile, even while paused. Answers [`Answer::Inspection`].
    Inspect,
    /// Reads an exact file name, including its ending, without trying it.
    /// Answers [`Answer::Inspection`].
    Preview {
        file: String,
    },
    /// Reloads and keeps an exact file name if the inspected profile still runs.
    /// Use the profile name and load time from [`Ask::Inspect`], or neither
    /// for the first install. Answers [`Answer::Done`]. A [`Reason::CannotKeep`]
    /// fault means the change was applied but could not be saved.
    Reload {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        recovery: Option<u64>,
        file: String,
        expected: Option<String>,
        loaded_ms: Option<u64>,
    },
    /// Only a reviewed, self-contained settings file. A separate request
    /// makes older services refuse instead of silently ignoring the digest.
    ApplyEdit {
        file: String,
        expected: String,
        loaded_ms: u64,
        sha256: String,
    },
    /// The rules with this fingerprint, if they run or a recording of this
    /// connection has keys typed under them. Answers [`Answer::Rules`].
    RulesOf {
        fingerprint: String,
    },
    /// Lets go of the keyboards while this connection wants to see keys as
    /// they are printed. Not the pause of the user.
    PlainKeys {
        on: bool,
    },
    /// Requests plain keys for the profile and load time from [`Ask::Inspect`].
    /// The same owner may repeat this to check the session and generation.
    /// Answers [`Answer::Done`]. Close the connection or turn off [`Ask::PlainKeys`]
    /// on the same connection to return to remapping.
    TryKeys {
        expected: String,
        loaded_ms: u64,
    },
    /// The names of the program in front, never a title; none if no window has
    /// the keyboard. Only one connection at a time can say it, and it counts
    /// for 10 s: say it again every 3 s.
    SetApp {
        names: Vec<String>,
        /// It is not known, and why.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        because: Option<String>,
        /// The same as a kind with facts; it counts more than the text.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<Reason>,
    },
    /// Lets go of all keyboards until [`Ask::Resume`].
    Pause,
    Resume,
    /// Starts or stops to keep the latest typing in memory. Stopping forgets.
    ///
    /// Starting has to be confirmed on the keyboard: it answers
    /// [`Answer::ConfirmOnKeyboard`] and later [`Answer::RecordBegan`] or
    /// [`Answer::RecordRefused`]. The recording belongs to this connection:
    /// only here [`Ask::Why`] and [`Ask::Save`] are answered, and it ends when
    /// the connection closes, or by itself after the time in `RecordBegan`,
    /// with [`Answer::RecordEnded`]. To go on, ask again while it runs: the
    /// time begins anew when that is confirmed. Any connection can stop it.
    Record {
        on: bool,
        /// The language of the notice that keyrx shows.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        japanese: bool,
    },
    /// The latest keys and why they came out like that. Answers
    /// [`Answer::Why`]. Names only keys that decide something, unless
    /// `all_keys`.
    Why {
        #[serde(default)]
        all_keys: bool,
        #[serde(default)]
        japanese: bool,
    },
    /// The recording, for a file. Answers [`Answer::Saved`], or
    /// [`Answer::Confirm`] if keys that can type stay readable and `confirmed`
    /// is false.
    Save {
        #[serde(default)]
        all_keys: bool,
        #[serde(default)]
        confirmed: bool,
    },
    /// The input method was switched, for profiles that ask for it. keyrx
    /// cannot see that by itself on every system.
    InputMethod {
        on: bool,
        language: String,
    },
    /// The screen was locked: the recorder stops and forgets.
    Lock,
    /// Ends the service.
    Stop,
}

/// One line from the service.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Reply {
    pub v: u32,
    pub id: u64,
    #[serde(flatten)]
    pub body: Body,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
// One at a time, on its way to a line of text.
#[allow(clippy::large_enum_variant)]
pub enum Body {
    Ok(Answer),
    Error(Fault),
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Answer {
    Done,
    Status(Status),
    News {
        status: Status,
    },
    Rules {
        fingerprint: String,
        layers: Vec<String>,
        /// The rules as a settings file; it has the same ids.
        text: String,
        blocks: Vec<RunningBlock>,
    },
    Inspection {
        /// None when there is no loaded profile. A preview always has one.
        live: Option<Box<Inspection>>,
    },
    ConfirmOnKeyboard {
        keys: Vec<String>,
        hold_seconds: f64,
        /// How long the service waits.
        seconds: f64,
        /// What to do, in English.
        text: String,
        /// keyrx itself says on the screen which program asks and what the
        /// keys mean. If not, that program is the only one who says it.
        notice: bool,
    },
    RecordBegan {
        /// It ends after this time.
        seconds: f64,
    },
    RecordRefused {
        because: Refused,
    },
    /// A recording that had begun is over and forgotten.
    RecordEnded {
        because: Refused,
    },
    Devices {
        devices: Vec<Device>,
    },
    Profiles {
        profiles: Vec<Profile>,
    },
    Checked {
        profile: String,
        form: String,
        rules: usize,
        layers: Vec<String>,
        /// Odd but allowed.
        notes: Vec<Problem>,
    },
    Trial {
        profile: String,
        seconds: f64,
        notes: Vec<Problem>,
    },
    TrialEnded {
        profile: String,
        kept: bool,
        because: Ended,
    },
    Why {
        /// Keys typed under other rules, oldest first.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        before: Vec<ExplainedBefore>,
        /// Keys typed since the rules changed last.
        #[serde(flatten)]
        now: Explained,
    },
    Saved {
        /// The same for keys typed under other rules, oldest first: a file
        /// can only be tried with one set of rules.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        before: Vec<SavedBefore>,
        /// The text of the recording file, with the latest keys.
        recording: String,
        /// The profile it was typed with.
        #[serde(default)]
        profile: Option<String>,
        masked: bool,
        /// Keys that can type and are readable in any of them.
        readable: Vec<String>,
    },
    /// Nothing was handed out: ask the user, then ask again with `confirmed`.
    Confirm {
        readable: Vec<String>,
        /// Every key would be readable.
        everything: bool,
    },
}

/// A rule of the profile that is running: only good for one fingerprint.
pub use keyrx_journal::RuleRef;

/// One reading of a profile, with the same rule ids as [`Answer::Rules`].
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Inspection {
    pub profile: String,
    pub form: String,
    /// Full path of the file read, including when it was the kept copy.
    pub path: String,
    /// Original file name with its ending. Older backups may lack this name.
    #[serde(default)]
    pub source_file: Option<String>,
    /// When the service read it, in milliseconds since the Unix epoch.
    /// For live profiles the service advances ties to the next millisecond.
    pub loaded_ms: u64,
    /// The kept copy has no line numbers from the original profile.
    pub from_backup: bool,
    pub notes: Vec<Problem>,
    pub fingerprint: String,
    /// The rules as a settings file. Places refer to the source file.
    pub text: String,
    pub layers: Vec<String>,
    pub blocks: Vec<RunningBlock>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct RunningBlock {
    #[serde(rename = "match")]
    pub pattern: String,
    pub rules: Vec<RunningRule>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct RunningRule {
    /// More than one for a chord.
    pub keys: Vec<String>,
    pub place: Option<Place>,
}

/// Why a recording did not begin, or ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refused {
    /// Nobody confirmed it, or its time was over.
    Time,
    /// Somebody asked to stop it.
    Asked,
    /// The screen was locked, or another user is there.
    Away,
    /// The keyboards are not held any more, or another profile is in use.
    Stopped,
}

/// How a trial ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ended {
    Kept,
    /// Nobody kept it in time.
    Time,
    /// Somebody asked to go back.
    Asked,
    /// The program that began it is gone.
    ClientGone,
    /// The emergency keys.
    Emergency,
    /// Another trial began.
    Replaced,
    /// The service stops.
    Stopped,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    /// The form it is written in: the ending of its file.
    pub form: String,
    pub in_use: bool,
}
