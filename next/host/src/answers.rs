//! From a request to its answer: everything the key loop has no time for.

use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;

use keyrx_engine::Key;
use keyrx_journal::{InputMethod, Language};

use crate::confirm::{HOLD, KEYS, WAIT};
use crate::control::Replies;
use crate::explained::{save, why};
use crate::load::Loaded;
use crate::orders::{
    Asker, Desk, InFront, NoRecord, Order, Profile, RecordNews, Recorded, TrialNews,
};
use crate::profiles::{Kept, Profiles};
use crate::protocol::{
    Answer, Ask, Body, Fault, FaultKind, Inspection, Profile as Listed, Reason, RunningBlock,
    RunningRule,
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
            Ask::Use { profile } => return self.try_out(&profile, owner, replies),
            Ask::Keep => return self.keep().map(Some),
            Ask::Back => return self.back().map(Some),
            Ask::News => return self.news(owner, replies),
            Ask::Rules => return self.running_rules().map(Some),
            Ask::Inspect => return self.inspection(self.wait(Order::Inspect)?).map(Some),
            Ask::Preview { file } => return self.preview(&file).map(Some),
            Ask::Reload {
                recovery,
                file,
                expected,
                loaded_ms,
            } => {
                return self
                    .reload(&file, expected, loaded_ms, recovery, None)
                    .map(Some)
            }
            Ask::ApplyEdit {
                file,
                expected,
                loaded_ms,
                sha256,
            } => {
                return self
                    .reload(&file, Some(expected), Some(loaded_ms), None, Some(&sha256))
                    .map(Some)
            }
            Ask::RulesOf { fingerprint } => {
                return self.rules(self.with(&fingerprint, owner)?).map(Some)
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
            Ask::Record { on: true, japanese } => return self.record(owner, japanese, replies),
            Ask::Record { on: false, .. } => Order::RecordOff,
            Ask::PlainKeys { on } => Order::PlainKeys(on, owner),
            Ask::TryKeys {
                expected,
                loaded_ms,
            } => return self.try_keys(expected, loaded_ms, owner),
            Ask::Why { all_keys, japanese } => return self.explain(owner, all_keys, japanese),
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
        self.done(order)
    }

    fn done(&self, order: Order) -> Answered {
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

    fn try_out(&self, name: &str, owner: u64, replies: &Replies) -> Answered {
        let profile = self.profiles.load(name)?;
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
        })?;
        Ok(None)
    }

    fn lock_kept(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.kept
            .lock()
            .unwrap_or_else(|broken| broken.into_inner())
    }

    fn keep(&self) -> Result<Answer, Fault> {
        let kept = self.lock_kept();
        let profile = self.wait(Order::Keep)?.ok_or(Reason::NoTrial)?;
        kept.write(&profile)?;
        Ok(Answer::Done)
    }

    fn reload(
        &self,
        file: &str,
        expected: Option<String>,
        loaded_ms: Option<u64>,
        recovery: Option<u64>,
        reviewed: Option<&str>,
    ) -> Result<Answer, Fault> {
        let refused = || {
            Fault::new(
                FaultKind::Busy,
                "設定または動作状態が変わったため読み込み直せません。状態を確認し、試用やキーの確認を終了してからやり直してください。",
            )
        };
        let guard = self
            .wait(|reply| Order::BeforeReload(recovery, reply))?
            .ok_or_else(refused)?;
        if guard.expected != expected || guard.loaded_ms != loaded_ms {
            return Err(refused());
        }
        let found = self.profiles.exact(file)?;
        if !guard.allows(&found.full_path()) {
            return Err(refused());
        }
        let profile = if let Some(digest) = reviewed {
            self.profiles.reviewed(found, digest)?
        } else {
            self.profiles.read(found)?
        };

        // A slow read must not hold up a client trying to keep a trial.
        let kept = self.lock_kept();
        let (reply, answer) = channel();
        self.give(Order::Reload(guard, profile, reply))?;
        // A timeout here could leave an applied change with nobody to save it.
        let applied = answer.recv().map_err(|_| Reason::ServiceEnds)?;
        let applied = applied.ok_or_else(refused)?;
        kept.write(&applied).map_err(|mut fault| {
            fault.message = format!("reload applied, but {}", fault.message);
            fault
        })?;
        Ok(Answer::Done)
    }

    fn try_keys(&self, expected: String, loaded_ms: u64, owner: u64) -> Answered {
        let granted = self.wait(|reply| Order::TryKeys {
            expected,
            loaded_ms,
            owner,
            reply,
        })?;
        if !granted {
            return Err(Fault::new(
                FaultKind::Busy,
                "cannot try keys in the current state. Refresh and try again",
            ));
        }
        Ok(Some(Answer::Done))
    }

    fn back(&self) -> Result<Answer, Fault> {
        let was = self.wait(Order::Back)?;
        Ok(was.then_some(Answer::Done).ok_or(Reason::NoTrial)?)
    }

    fn news(&self, owner: u64, replies: &Replies) -> Answered {
        let replies = replies.clone();
        let tell = Box::new(move |status| replies.from_loop(Body::Ok(Answer::News { status })));
        self.give(Order::News { owner, tell })?;
        Ok(None)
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
    fn record(&self, owner: u64, japanese: bool, replies: &Replies) -> Answered {
        let asker = Asker {
            owner,
            program: replies.program.to_string(),
            japanese,
        };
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
        })?;
        Ok(None)
    }

    fn explain(&self, owner: u64, all_keys: bool, japanese: bool) -> Answered {
        let language = if japanese {
            Language::Japanese
        } else {
            Language::English
        };
        why(&self.recorded(owner)?, all_keys, language).map(Some)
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

    fn running_rules(&self) -> Result<Answer, Fault> {
        let running = self.wait(Order::Running)?;
        self.rules(running.ok_or(Reason::NoRules)?)
    }

    fn rules(&self, Profile { loaded, .. }: Profile) -> Result<Answer, Fault> {
        let (text, blocks) = self.text_and_blocks(&loaded)?;
        Ok(Answer::Rules {
            blocks,
            fingerprint: loaded.fingerprint,
            layers: loaded.keymap.layers.clone(),
            text,
        })
    }

    fn preview(&self, file: &str) -> Result<Answer, Fault> {
        let found = self.profiles.exact(file)?;
        self.inspection(Some(self.profiles.read(found)?))
    }

    fn inspection(&self, profile: Option<Profile>) -> Result<Answer, Fault> {
        let Some(Profile { name, loaded }) = profile else {
            return Ok(Answer::Inspection { live: None });
        };
        let (text, blocks) = self.text_and_blocks(&loaded)?;
        let view = Inspection {
            profile: name,
            form: loaded.form,
            path: loaded.path,
            source_file: loaded.source_file,
            loaded_ms: loaded.loaded_ms,
            from_backup: loaded.from_backup,
            notes: loaded.notes,
            fingerprint: loaded.fingerprint,
            text,
            layers: loaded.keymap.layers.clone(),
            blocks,
        };
        Ok(Answer::Inspection {
            live: Some(Box::new(view)),
        })
    }

    fn text_and_blocks(&self, loaded: &Loaded) -> Result<(String, Vec<RunningBlock>), Fault> {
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
        Ok((text, blocks.collect()))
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
