//! From a request to its answer: everything the key loop has no time for.

use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;

use keyrx_engine::Key;
use keyrx_journal::{InputMethod, Language};

use crate::confirm::{HOLD, KEYS, WAIT};
use crate::control::Replies;
use crate::explained::{save, why};
use crate::orders::{
    Asker, Desk, InFront, NoRecord, Order, Profile, RecordNews, Recorded, TrialNews,
};
use crate::profiles::{Kept, Profiles};
use crate::protocol::{
    Answer, Ask, Body, Fault, FaultKind, Profile as Listed, Reason, RunningBlock, RunningRule,
};

/// The loop answers within microseconds, or something is wrong with it.
const PATIENCE: Duration = Duration::from_secs(2);

type Answered = Result<Option<Answer>, Fault>;

pub struct Answers {
    pub desk: Desk,
    pub profiles: Profiles,
    /// Locked from the question to the loop until it is written, so that the
    /// file always has the profile that was kept last.
    pub kept: Mutex<Kept>,
}

impl Answers {
    /// `None`: the loop sends the answers itself.
    ///
    /// # Errors
    ///
    /// What the program that asked is told.
    pub fn to(&self, ask: Ask, owner: u64, replies: &Replies) -> Answered {
        let order = match ask {
            Ask::Status => return Ok(Some(Answer::Status(self.wait(Order::Status)?))),
            Ask::Devices => {
                let devices = self.wait(Order::Devices)?;
                return Ok(Some(Answer::Devices { devices }));
            }
            Ask::Profiles => return self.list().map(Some),
            Ask::Check { profile } => return check(&self.profiles, &profile).map(Some),
            Ask::Use { profile } => {
                self.try_out(self.profiles.load(&profile)?, owner, replies)?;
                return Ok(None);
            }
            Ask::Keep => return self.keep().map(Some),
            Ask::Back => return self.back().map(Some),
            Ask::News => {
                self.news(owner, replies)?;
                return Ok(None);
            }
            Ask::Rules => {
                let running = self.wait(Order::Running)?;
                return self.rules(&running.ok_or(Reason::NoRules)?).map(Some);
            }
            Ask::RulesOf { fingerprint } => {
                return self.rules(&self.with(&fingerprint, owner)?).map(Some)
            }
            Ask::SetApp {
                names,
                because,
                reason,
            } => {
                let known = reason.filter(|r| *r != Reason::Unknown);
                let because = known.or(because.map(Reason::other));
                return self.set_app(InFront { names, because }, owner, replies);
            }
            Ask::Record { on: true, japanese } => {
                let program = replies.program.to_string();
                let asker = Asker {
                    owner,
                    program,
                    japanese,
                };
                self.record(asker, replies)?;
                return Ok(None);
            }
            Ask::Record { on: false, .. } => Order::RecordOff,
            Ask::PlainKeys { on } => Order::PlainKeys(on, owner),
            Ask::Why { all_keys, japanese } => {
                let language = if japanese {
                    Language::Japanese
                } else {
                    Language::English
                };
                return why(&self.recorded(owner)?, all_keys, language).map(Some);
            }
            Ask::Save {
                all_keys,
                confirmed,
            } => return save(&self.recorded(owner)?, all_keys, confirmed).map(Some),
            Ask::InputMethod { on, language } => Order::InputMethod(InputMethod { on, language }),
            Ask::Pause => Order::Pause,
            Ask::Resume => Order::Resume,
            Ask::Lock => Order::Locked,
            Ask::Stop => Order::Stop,
        };
        // An answer to another question means that this order was carried out.
        if !matches!(order, Order::Stop) {
            self.give(order)?;
            self.wait(Order::Status)?;
        } else {
            self.give(order)?;
        }
        Ok(Some(Answer::Done))
    }

    fn give(&self, order: Order) -> Result<(), Fault> {
        let given = self.desk.give(order);
        given.then_some(()).ok_or(Reason::ServiceEnds.into())
    }

    /// Asks the loop and waits for its answer.
    fn wait<T>(&self, order: impl FnOnce(Sender<T>) -> Order) -> Result<T, Fault> {
        let (reply, answer) = channel();
        self.give(order(reply))?;
        let answer = answer.recv_timeout(PATIENCE);
        answer.map_err(|_| Reason::KeysDoNotAnswer.into())
    }

    fn list(&self) -> Result<Answer, Fault> {
        let in_use = self.wait(Order::Status)?.profile;
        let listed = |name: String, form| Listed {
            in_use: in_use.as_ref() == Some(&name),
            name,
            form,
        };
        let found = self.profiles.list()?.into_iter();
        let profiles = found.map(|f| listed(f.name, f.form)).collect();
        Ok(Answer::Profiles { profiles })
    }

    fn try_out(&self, profile: Profile, owner: u64, replies: &Replies) -> Result<(), Fault> {
        let (name, notes) = (profile.name.clone(), profile.loaded.notes.clone());
        let replies = replies.clone();
        let tell = Box::new(move |news| {
            let profile = name.clone();
            replies.from_loop(Body::Ok(match news {
                TrialNews::Began { seconds } => Answer::Trial {
                    profile,
                    seconds,
                    notes: notes.clone(),
                },
                TrialNews::Ended(because) => Answer::TrialEnded {
                    profile,
                    kept: because == crate::protocol::Ended::Kept,
                    because,
                },
            }));
        });
        self.give(Order::Use {
            profile,
            owner,
            tell,
        })
    }

    fn keep(&self) -> Result<Answer, Fault> {
        let kept = self
            .kept
            .lock()
            .unwrap_or_else(|broken| broken.into_inner());
        let profile = self.wait(Order::Keep)?.ok_or(Reason::NoTrial)?;
        kept.write(&profile)?;
        Ok(Answer::Done)
    }

    fn back(&self) -> Result<Answer, Fault> {
        let was = self.wait(Order::Back)?;
        Ok(was.then_some(Answer::Done).ok_or(Reason::NoTrial)?)
    }

    fn news(&self, owner: u64, replies: &Replies) -> Result<(), Fault> {
        let replies = replies.clone();
        let tell = Box::new(move |status| replies.from_loop(Body::Ok(Answer::News { status })));
        self.give(Order::News { owner, tell })
    }

    fn set_app(&self, now: InFront, owner: u64, replies: &Replies) -> Answered {
        let program = replies.program.to_string();
        let taken = self.wait(|reply| Order::App {
            now,
            owner,
            program,
            reply,
        })?;
        taken.map_err(|program| Reason::AppsTaken { program })?;
        Ok(Some(Answer::Done))
    }

    /// Any program of this user can ask, so somebody at the keyboard has to
    /// agree. The loop says how it went.
    fn record(&self, asker: Asker, replies: &Replies) -> Result<(), Fault> {
        let replies = replies.clone();
        let tell = Box::new(move |news| {
            replies.from_loop(Body::Ok(match news {
                RecordNews::Waits { notice } => ask_to_confirm(notice),
                RecordNews::Began { seconds } => Answer::RecordBegan { seconds },
                RecordNews::Refused(because) => Answer::RecordRefused { because },
                RecordNews::Ended(because) => Answer::RecordEnded { because },
            }));
        });
        let asked = self.wait(|reply| Order::Record { asker, tell, reply })?;
        asked.map_err(|why| {
            Fault::from(match why {
                NoRecord::Rest { seconds } => {
                    // Never less than it is.
                    let left = Duration::try_from_secs_f64(seconds).unwrap_or_default();
                    let seconds = left.as_secs() + u64::from(left.subsec_nanos() > 0);
                    Reason::AskAgainLater { seconds }
                }
                NoRecord::Taken => Reason::RecordTaken,
                NoRecord::NoKeyboard => Reason::NoKeyboard,
                NoRecord::Busy => Reason::RecordAsked,
                NoRecord::Away => Reason::SessionAway,
                NoRecord::Unknown => Reason::SessionUnknown,
            })
        })
    }

    /// The rules with this fingerprint: those that run, or in a recording of
    /// this connection those of an earlier part.
    fn with(&self, fingerprint: &str, owner: u64) -> Result<Profile, Fault> {
        let running = self.wait(Order::Running)?;
        let recorded = self.wait(|reply| Order::Take(owner, reply))?;
        let parts = recorded.into_iter();
        let parts = parts.flat_map(|r| r.before.into_iter().map(|(p, _)| p).chain([r.now]));
        let known = running.into_iter().chain(parts.filter_map(|p| p.profile));
        let mut fits = known.filter(|p| p.loaded.fingerprint == fingerprint);
        Ok(fits.next().ok_or(Reason::RulesUnknown)?)
    }

    fn rules(&self, Profile { loaded, .. }: &Profile) -> Result<Answer, Fault> {
        let text = self.profiles.plain(&loaded.keymap);
        let text = text.map_err(|e| Fault::new(FaultKind::Files, e.message))?;
        let mut places = loaded.numbered().1.into_iter();
        let blocks = loaded.keymap.blocks.iter().map(|block| RunningBlock {
            pattern: block.pattern.clone(),
            rules: block
                .rules()
                .iter()
                .map(|rule| RunningRule {
                    keys: rule.keys().map(name).collect(),
                    place: places.next().flatten(),
                })
                .collect(),
        });
        Ok(Answer::Rules {
            blocks: blocks.collect(),
            fingerprint: loaded.fingerprint.clone(),
            layers: loaded.keymap.layers.clone(),
            text,
        })
    }

    /// The recording as it is in the loop. It leaves this process only through
    /// [`why`] and [`save`], which somebody has to ask for.
    fn recorded(&self, owner: u64) -> Result<Recorded, Fault> {
        let taken = self.wait(|reply| Order::Take(owner, reply))?;
        Ok(taken.ok_or(Reason::RecordsNothing)?)
    }
}

fn name(key: Key) -> String {
    key.name().unwrap_or("?").to_owned()
}

#[allow(clippy::cast_precision_loss)] // a few seconds
fn ask_to_confirm(notice: bool) -> Answer {
    let mut text = "To allow a recording, hold Enter and Space together for one second.".to_owned();
    if !notice {
        text += " keyrx could not show a notice of its own on the screen.";
    }
    Answer::ConfirmOnKeyboard {
        keys: KEYS.map(name).to_vec(),
        hold_seconds: HOLD as f64 / 1e6,
        seconds: WAIT as f64 / 1e6,
        text,
        notice,
    }
}

/// Reads a profile and says what is in it.
///
/// # Errors
///
/// What is wrong with it.
pub fn check(profiles: &Profiles, name: &str) -> Result<Answer, Fault> {
    let Profile { name, loaded } = profiles.load(name)?;
    let rules = loaded.keymap.blocks.iter().flat_map(|b| b.rules());

    Ok(Answer::Checked {
        profile: name,
        form: loaded.form,
        rules: rules.count(),
        layers: loaded.keymap.layers.clone(),
        notes: loaded.notes,
    })
}
