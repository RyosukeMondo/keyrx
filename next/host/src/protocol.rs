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
use serde_json::Value;

pub use crate::load::{Place, Problem};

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
    /// Lets go of all keyboards until [`Ask::Resume`].
    Pause,
    Resume,
    /// Leaves all keyboards alone for the program that asks, so that a field
    /// of its window gets plain keys. It ends with `on: false`, with
    /// [`Ask::Resume`], with a new trial, or when the connection closes: a
    /// program that dies leaves no pause behind. A pause of the user stays.
    PlainKeys {
        on: bool,
    },
    /// Starts or stops to keep the latest typing in memory. Stopping forgets.
    Record {
        on: bool,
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
pub enum Body {
    Ok(Answer),
    Error(Fault),
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Answer {
    Done,
    Status(Status),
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
        /// `keyrx_journal::Card`, oldest first.
        cards: Vec<Value>,
        /// Where the rule of each card is, in the same order.
        places: Vec<Option<Place>>,
        /// Recording began while a key was down: answers can be wrong until
        /// that key was released.
        in_the_middle: bool,
    },
    Saved {
        /// The text of the recording file.
        recording: String,
        masked: bool,
        /// Keys that can type and are readable in it.
        readable: Vec<String>,
    },
    /// Nothing was handed out: ask the user, then ask again with `confirmed`.
    Confirm {
        readable: Vec<String>,
        /// Every key would be readable.
        everything: bool,
    },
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

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Status {
    pub version: String,
    pub mode: Mode,
    /// The profile in use, on trial or not. When the mode is not `remapping`
    /// it is what [`Ask::Resume`] would use.
    pub profile: Option<String>,
    /// Seconds left to keep it, if it is on trial.
    pub trial_seconds_left: Option<f64>,
    /// How many keyboards the service holds.
    pub keyboards_held: usize,
    pub layers_on: Vec<String>,
    /// The latest typing is kept in memory. A screen must show it.
    pub recording: bool,
    pub crashes_in_a_row: u32,
    /// Things the user should know, in English.
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Remapping,
    /// No profile was ever kept: the keyboards are untouched.
    NoProfile,
    /// Somebody asked for a pause, or a program for plain keys: the keyboards are untouched.
    Paused,
    /// The emergency keys were pressed: the keyboards are untouched.
    Emergency,
    /// The service crashed several times in a row: the keyboards are untouched.
    PassThrough,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Device {
    pub name: String,
    pub state: DeviceState,
    /// Why it could not be taken.
    pub problem: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceState {
    /// keyrx was not told to use it.
    NotChosen,
    /// Chosen, but there is nothing to do with it now: no rule is for it, or
    /// the service is paused.
    Untouched,
    /// It is taken as soon as all its keys are up.
    WaitingForKeysUp,
    Held,
    /// It could not be taken; the service tries again.
    Failed,
    /// Only said by the CLI: there is no service, but this keyboard is there.
    NoService,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    /// The form it is written in: the ending of its file.
    pub form: String,
    pub in_use: bool,
}

/// Why a request failed.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Fault {
    pub kind: FaultKind,
    pub message: String,
    /// What is wrong with the profile, each with its line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<Problem>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaultKind {
    NotUnderstood,
    /// The service speaks another [`VERSION`].
    OtherVersion,
    NoSuchProfile,
    BadProfile,
    NotRecording,
    NoTrial,
    /// The key loop did not answer in time.
    Busy,
    /// Reading or writing a file failed.
    Files,
    /// Only said by the CLI: no service listens on the socket.
    NoService,
}

impl Fault {
    pub fn new(kind: FaultKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            problems: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn requests_are_flat_lines() {
        let line = r#"{"v":1,"id":7,"ask":"use","profile":"work"}"#;
        let request: Request = serde_json::from_str(line).unwrap();
        let profile = "work".to_owned();
        assert_eq!(request.ask, Ask::Use { profile });
        assert_eq!(serde_json::to_string(&request).unwrap(), line);
        let short = r#"{"v":1,"ask":"why"}"#;
        let request: Request = serde_json::from_str(short).unwrap();
        let (all_keys, japanese) = (false, false);
        assert_eq!(request.ask, Ask::Why { all_keys, japanese });
    }

    #[test]
    fn replies_say_ok_or_error() {
        let reply = |body| Reply { v: 1, id: 2, body };
        let done = serde_json::to_string(&reply(Body::Ok(Answer::Done))).unwrap();
        assert_eq!(done, r#"{"v":1,"id":2,"ok":{"is":"done"}}"#);
        let fault = Fault::new(FaultKind::NoTrial, "x");
        let text = serde_json::to_string(&reply(Body::Error(fault.clone()))).unwrap();
        assert_eq!(
            text,
            r#"{"v":1,"id":2,"error":{"kind":"no_trial","message":"x"}}"#
        );
        let back: Reply = serde_json::from_str(&text).unwrap();
        assert_eq!(back.body, Body::Error(fault));
    }
}
