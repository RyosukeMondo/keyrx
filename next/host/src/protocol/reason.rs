//! Every sentence of the service that a user can see, as a kind with its facts.
//!
//! The English text is made from them (`to_string`), so the two cannot differ,
//! and a window can say the same in another language. The list for programs is
//! in `docs/rebuild/21-linux-host.md`, "Sentences".

use std::fmt::{Display, Formatter, Result};

use serde::{Deserialize, Serialize};

use super::{FaultKind, Place};
use crate::off;

/// Facts of a sentence. New kinds can come at any time.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason {
    // Why a keyboard could not be taken.
    /// Another keyrx uses it.
    AnotherKeyrx,
    NoRight {
        path: String,
    },
    HeldByAnother,
    Gone,
    CannotRead {
        path: String,
        detail: String,
    },
    CannotLock {
        detail: String,
    },

    // What the user should know.
    EmergencyKeys,
    /// The service hung, and nobody can say what was pressed meanwhile.
    KeysLost,
    Crashed {
        times: u32,
    },
    CrashesNotCounted {
        detail: String,
    },
    /// Other programs change keys, so keyrx does not.
    StandsBy {
        programs: Vec<String>,
    },
    /// Other programs change keys, and keyrx does, too.
    Beside {
        programs: Vec<String>,
    },
    KeptUnreadable {
        detail: String,
    },
    KeptDamaged,
    /// The file is not what was kept.
    KeptChanged {
        profile: String,
    },
    KeptUnusable {
        profile: String,
        because: Box<Reason>,
    },
    RulesOff {
        #[serde(rename = "match")]
        pattern: String,
        rules: usize,
        places: Vec<Place>,
        because: Box<Reason>,
    },
    ProgramUnknown {
        rules: usize,
        places: Vec<Place>,
        because: Box<Reason>,
    },

    /// Other programs did not see these keys come up. Only Linux: there a tap
    /// helps while keyrx leaves the keyboard alone.
    KeysStayDown {
        keys: Vec<String>,
    },

    // Why it is not known which program is in front.
    AppsNotRunning,
    AppsEnded,
    AppsSilent,
    NotAskedYet,
    GnomeWayland,
    KdeDesktopFile,
    KdeSwitchedOff,
    DesktopTellsNobody,
    DesktopSilent,
    NoWindowManager,
    WindowManagerSilent,
    ProgramWithoutName,

    // Why a request failed.
    ServiceEnds,
    KeysDoNotAnswer,
    AppsTaken {
        program: String,
    },
    AskAgainLater {
        seconds: u64,
    },
    RecordTaken,
    RecordAsked,
    NoKeyboard,
    SessionAway,
    SessionUnknown,
    RecordsNothing,
    NoRules,
    RulesUnknown,
    NoTrial,
    NoSuchProfile {
        profile: String,
        folder: String,
    },
    ProfileHasProblems {
        profile: String,
    },
    ProfileSlow {
        profile: String,
        limit_ms: u64,
    },
    ProfileReading,
    TooManyPrograms {
        most: usize,
    },
    CannotKeep {
        detail: String,
    },

    /// In the words of the system or of another program.
    Other {
        detail: String,
    },
    /// From a newer program. Its text stands beside it.
    #[serde(other)]
    Unknown,
}

/// Longer than any reason or name that makes sense.
const LONGEST: usize = 300;

pub fn harmless(text: &str) -> String {
    let text = text.chars().filter(|c| !c.is_control());
    text.take(LONGEST).collect()
}

impl Reason {
    pub fn other(detail: impl Into<String>) -> Self {
        let detail = detail.into();
        Self::Other { detail }
    }

    /// Said by another program: what is no short plain text is made one.
    #[must_use]
    pub fn from_outside(self) -> Self {
        let text = self.to_string();
        let plain = harmless(&text);
        if plain == text {
            self
        } else {
            Self::other(plain)
        }
    }

    /// Which error it is, if a request failed because of it.
    #[must_use]
    pub const fn fault_kind(&self) -> FaultKind {
        match self {
            Self::NoKeyboard | Self::SessionAway | Self::SessionUnknown | Self::RecordsNothing => {
                FaultKind::NotRecording
            }
            Self::NoRules | Self::RulesUnknown => FaultKind::NoProfile,
            Self::NoTrial => FaultKind::NoTrial,
            Self::NoSuchProfile { .. } => FaultKind::NoSuchProfile,
            Self::ProfileHasProblems { .. } | Self::ProfileSlow { .. } => FaultKind::BadProfile,
            Self::CannotKeep { .. } => FaultKind::Files,
            _ => FaultKind::Busy,
        }
    }

    fn of_keyboard(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(match self {
            Self::AnotherKeyrx => "another keyrx uses it: stop that one, then `keyrx resume`",
            Self::NoRight { path } => {
                return write!(
                    f,
                    "no right to read {path}; see next/os-linux/system/README.md for the group \
                     and the udev rule"
                )
            }
            Self::HeldByAnother => "another program holds it",
            Self::Gone => "it is gone",
            Self::CannotRead { path, detail } => return write!(f, "{path}: {detail}"),
            Self::CannotLock { detail } => {
                return write!(f, "a keyboard cannot be locked: {detail}")
            }
            _ => return self.of_service(f),
        })
    }

    fn of_service(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::EmergencyKeys => f.write_str(
                "the emergency keys were pressed, so no keyboard is used; `keyrx resume` uses \
                 them again",
            ),
            Self::KeysLost => f.write_str(
                "the service hung, and more was pressed meanwhile than the computer keeps (a key \
                 that is held down is enough). The emergency keys may have been among it, so no \
                 keyboard is used; `keyrx resume` uses them again",
            ),
            Self::Crashed { times } => write!(
                f,
                "the service crashed {times} times in a row, so it touches no keyboard; \
                 `keyrx resume` tries again"
            ),
            Self::CrashesNotCounted { detail } => write!(
                f,
                "crashes cannot be counted, so no keyboard is touched: {detail}; \
                 `keyrx resume` uses it anyway"
            ),
            Self::StandsBy { programs } => write!(
                f,
                "{} is running and changes keys, too, so keyrx stands by. End it to use \
                 keyrx, or `keyrx resume` uses both: then some rules of one of them do not work",
                programs.join(", ")
            ),
            Self::Beside { programs } => write!(
                f,
                "{} is running and changes keys, too: some rules may not work",
                programs.join(", ")
            ),
            Self::KeptUnreadable { detail } => {
                write!(f, "the kept profile cannot be read: {detail}")
            }
            Self::KeptDamaged => f.write_str(
                "the kept profile is damaged; choose one again with `keyrx profiles use`",
            ),
            Self::KeptChanged { profile } => kept(f, profile, "was changed since it was kept"),
            Self::KeptUnusable { profile, because } => {
                kept(f, profile, &format!("cannot be used now ({because})"))
            }
            Self::RulesOff {
                pattern,
                rules,
                places,
                because,
            } => off::sentence(f, pattern, *rules, places, because),
            Self::ProgramUnknown {
                rules,
                places,
                because,
            } => off::app_sentence(f, *rules, places, because),
            Self::KeysStayDown { keys } => write!(
                f,
                "for other programs {keys} is still down, and keyrx has no right to write to the \
                 keyboard, which would end it. `keyrx pause`, press and release {keys}, then \
                 `keyrx resume`",
                keys = keys.join(" and ")
            ),
            _ => self.of_program(f),
        }
    }

    fn of_program(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(match self {
            Self::AppsNotRunning => "`keyrx apps` does not run in your desktop session",
            Self::AppsEnded => "the program that told it has ended (`keyrx apps`)",
            Self::AppsSilent => "the program that tells it does not answer (`keyrx apps`)",
            Self::NotAskedYet => "the desktop was not asked yet",
            Self::GnomeWayland => {
                "GNOME on Wayland tells it to no program without an extension; a session with \
                 X11 does"
            }
            Self::KdeDesktopFile => {
                "KDE tells it only to a program with a desktop file, so keyrx-apps.desktop has \
                 to be in /usr/share/applications; or this version of KDE tells it no more"
            }
            Self::KdeSwitchedOff => {
                "`keyrx apps` was told not to ask KDE (--without-kde or KEYRX_WITHOUT_KDE)"
            }
            Self::DesktopTellsNobody => "this desktop does not tell it to programs",
            Self::DesktopSilent => "the desktop does not answer",
            Self::NoWindowManager => "no window manager runs that tells it (EWMH)",
            Self::WindowManagerSilent => "the window manager does not tell it (_NET_ACTIVE_WINDOW)",
            Self::ProgramWithoutName => "the program of the window in front does not say its name",
            _ => return self.of_request(f),
        })
    }

    fn of_request(&self, f: &mut Formatter<'_>) -> Result {
        f.write_str(match self {
            Self::ServiceEnds => "the service is ending",
            Self::KeysDoNotAnswer => "the part that handles keys does not answer",
            Self::RecordTaken => "another program records already",
            Self::RecordAsked => "another program waits for the keys that confirm a recording",
            Self::NoKeyboard => "nothing can be recorded while the keyboards are untouched",
            Self::SessionAway => {
                "nothing is recorded while the screen is locked or another user is there"
            }
            Self::SessionUnknown => {
                "nothing tells whether the screen is locked (there is no logind), so nothing \
                 is recorded; `keyrx run --record-without-logind` allows it"
            }
            Self::RecordsNothing => {
                "this connection records nothing: only the program that asked for a recording \
                 can read it, as long as it is connected"
            }
            Self::NoRules => "no rules are running",
            Self::RulesUnknown => "no rules with this fingerprint are running or in this recording",
            Self::NoTrial => "no profile is on trial",
            Self::ProfileReading => "another profile is still being read",
            Self::Unknown => "it does not say why",
            _ => return self.with_facts(f),
        })
    }

    fn with_facts(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::AppsTaken { program } => write!(
                f,
                "another program says already which application is in front: {program}"
            ),
            Self::AskAgainLater { seconds } => write!(
                f,
                "nobody confirmed the last question, so nobody can ask again for {seconds} s"
            ),
            Self::NoSuchProfile { profile, folder } => {
                write!(f, "there is no profile \"{profile}\" in {folder}")
            }
            Self::ProfileHasProblems { profile } => {
                write!(f, "profile \"{profile}\" is not used: it has problems")
            }
            Self::ProfileSlow { profile, limit_ms } => {
                let limit = std::time::Duration::from_millis(*limit_ms).as_secs_f32();
                write!(f, "profile \"{profile}\" took more than {limit} s to read")
            }
            Self::TooManyPrograms { most } => write!(
                f,
                "too many programs are connected (at most {most}), so only status, pause, \
                 resume, record off, lock and stop work"
            ),
            Self::CannotKeep { detail } => write!(f, "it cannot be kept: {detail}"),
            Self::Other { detail } => f.write_str(detail),
            // All others were said above: a test goes through them.
            _ => f.write_str("?"),
        }
    }
}

fn kept(f: &mut Formatter<'_>, profile: &str, why: &str) -> Result {
    write!(
        f,
        "the file of profile \"{profile}\" {why}; the kept version is in use. \
         `keyrx profiles use {profile}` tries the file"
    )
}

impl Display for Reason {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        self.of_keyboard(f)
    }
}
