//! What the service says about itself and the keyboards.

use serde::{Deserialize, Serialize};

use super::{AppRulesOff, Presence, Reason, RulesOff};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Status {
    pub version: String,
    pub mode: Mode,
    /// Only an explicit reload of this stop may restart remapping.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<u64>,
    /// The profile in use, on trial or not. When the mode is not `remapping`
    /// it is what [`Ask::Resume`](super::Ask::Resume) would use.
    pub profile: Option<String>,
    /// The rules that keys go through now; `None` in every mode but
    /// `remapping`.
    pub running: Option<Running>,
    /// The rules that come back when no program wants plain keys any more;
    /// `None` in every mode but `plain_keys`.
    #[serde(default)]
    pub returns: Option<Running>,
    /// Seconds left to keep it, if it is on trial.
    pub trial_seconds_left: Option<f64>,
    /// How many keyboards the service holds.
    pub keyboards_held: usize,
    /// Every keyboard that is plugged in, used or not.
    #[serde(default)]
    pub keyboards: Vec<Device>,
    pub layers_on: Vec<String>,
    /// The latest typing is kept in memory. A screen must show it.
    pub recording: bool,
    /// The program it is for.
    #[serde(default)]
    pub recording_for: Option<String>,
    /// It ends then.
    #[serde(default)]
    pub recording_seconds_left: Option<f64>,
    /// Whether keyrx itself shows on the screen that somebody records or asks
    /// to; `None` if nobody does, or it is not known yet.
    #[serde(default)]
    pub recording_notice: Option<bool>,
    /// The program that says which one is in front, for rules that ask. There
    /// is one at a time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_front_from: Option<String>,
    /// Seconds left to confirm a recording on the keyboard.
    pub record_seconds_left: Option<f64>,
    pub session: Presence,
    pub crashes_in_a_row: u32,
    /// Other programs that change keys and run now.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_remappers: Vec<String>,
    /// Names of keys that stay down in a place where keyrx may release nothing;
    /// pressing and releasing the real key helps. `notes` says it, too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stuck_keys: Vec<String>,
    /// Rules of the profile that cannot apply here; `notes` says it, too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules_off: Vec<RulesOff>,
    /// Only if the profile has rules for single programs and nobody knows which
    /// one is in front.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_rules_off: Option<AppRulesOff>,
    /// The program for which the system hides all keys from keyrx now, as macOS
    /// does while a password is typed; empty if nobody knows which. `notes`
    /// says it, too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keys_hidden_by: Option<String>,
    /// Things the user should know, in English.
    pub notes: Vec<String>,
    /// The same as kinds with facts, in the same order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<Reason>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Running {
    pub profile: String,
    pub form: String,
    pub on_trial: bool,
    pub rules: usize,
    pub fingerprint: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Remapping,
    /// No profile was ever kept: the keyboards are untouched.
    NoProfile,
    /// Somebody asked for a pause: the keyboards are untouched.
    Paused,
    /// The emergency keys were pressed: the keyboards are untouched.
    Emergency,
    /// The service crashed several times in a row: the keyboards are untouched.
    PassThrough,
    /// A program wants to see keys as they are printed.
    PlainKeys,
    /// Another program that changes keys runs ([`Status::other_remappers`]), so
    /// the keyboards are untouched. [`Ask::Resume`](super::Ask::Resume) uses them all the same.
    StandingBy,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Device {
    pub name: String,
    pub state: DeviceState,
    /// Why it could not be taken.
    pub problem: Option<String>,
    /// The same as a kind with facts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<Reason>,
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
