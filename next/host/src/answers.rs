//! From a request to its answer: everything the key loop has no time for.

use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;

use keyrx_engine::Key;
use keyrx_journal::{
    explain, mask, replay, telling_keys, InputMethod, Language, Recording, Reveals,
};

use crate::control::Replies;
use crate::load::Loaded;
use crate::orders::{Desk, Order, Profile, TrialNews};
use crate::profiles::{Kept, Profiles};
use crate::protocol::{Answer, Ask, Body, Fault, FaultKind, Profile as Listed};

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
            Ask::Record { on } => return self.record(on).map(Some),
            Ask::Why { all_keys, japanese } => return self.why(all_keys, japanese).map(Some),
            Ask::Save {
                all_keys,
                confirmed,
            } => return self.save(all_keys, confirmed).map(Some),
            Ask::InputMethod { on, language } => Order::InputMethod(InputMethod { on, language }),
            Ask::Pause => Order::Pause,
            Ask::Resume => Order::Resume,
            Ask::PlainKeys { on } => Order::PlainKeys(owner, on),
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
        let fault = || Fault::new(FaultKind::Busy, "the service is ending");
        given.then_some(()).ok_or_else(fault)
    }

    /// Asks the loop and waits for its answer.
    fn wait<T>(&self, order: impl FnOnce(Sender<T>) -> Order) -> Result<T, Fault> {
        let (reply, answer) = channel();
        self.give(order(reply))?;
        answer.recv_timeout(PATIENCE).map_err(|_| {
            let message = "the part that handles keys does not answer";
            Fault::new(FaultKind::Busy, message)
        })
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
        let profile = self.wait(Order::Keep)?.ok_or_else(no_trial)?;
        kept.write(&profile)?;
        Ok(Answer::Done)
    }

    fn back(&self) -> Result<Answer, Fault> {
        let was = self.wait(Order::Back)?;
        was.then_some(Answer::Done).ok_or_else(no_trial)
    }

    fn record(&self, on: bool) -> Result<Answer, Fault> {
        if self.wait(|reply| Order::Record(on, reply))? == on {
            return Ok(Answer::Done);
        }
        let message = "nothing can be recorded while the keyboards are untouched";
        Err(Fault::new(FaultKind::NotRecording, message))
    }

    /// The recording as it is in the loop. It leaves this process only through
    /// [`Self::why`] and [`Self::save`], which somebody has to ask for.
    fn recorded(&self) -> Result<(Recording, Loaded), Fault> {
        let taken = self.wait(|reply| Order::Take(Reveals::AllKeys, reply))?;
        taken.ok_or_else(|| {
            let message = "nothing is being recorded: `keyrx record on` starts it";
            Fault::new(FaultKind::NotRecording, message)
        })
    }

    fn why(&self, all_keys: bool, japanese: bool) -> Result<Answer, Fault> {
        let (mut recording, loaded) = self.recorded()?;
        if !all_keys {
            recording = mask(&recording, &loaded.keymap);
        }
        let language = if japanese {
            Language::Japanese
        } else {
            Language::English
        };
        let handled = replay(&recording, &loaded.keymap);
        let cards = explain(&recording, &handled, &loaded.keymap, language);
        // The same again with numbers for lines tells which rules they are.
        let (numbered, places) = loaded.numbered();
        let numbers = explain(&recording, &handled, &numbered, language);
        let place = |number: u32| places.get(number.checked_sub(1)? as usize)?.clone();
        let places = numbers.iter().map(|c| c.line.and_then(place)).collect();
        let cards: Result<_, _> = cards.iter().map(serde_json::to_value).collect();
        let cards = cards.map_err(|e| Fault::new(FaultKind::Files, e.to_string()))?;
        Ok(Answer::Why {
            cards,
            places,
            in_the_middle: recording.start.in_the_middle,
        })
    }

    fn save(&self, all_keys: bool, confirmed: bool) -> Result<Answer, Fault> {
        let (recording, loaded) = self.recorded()?;
        let telling = telling_keys(&loaded.keymap).into_iter();
        let readable: Vec<String> = telling.filter_map(Key::name).map(str::to_owned).collect();
        if !confirmed && (all_keys || !readable.is_empty()) {
            let everything = all_keys;
            return Ok(Answer::Confirm {
                readable,
                everything,
            });
        }
        let recording = if all_keys {
            recording
        } else {
            mask(&recording, &loaded.keymap)
        };
        let text = recording.to_text();
        let text = text.map_err(|e| Fault::new(FaultKind::Files, e.to_string()))?;
        Ok(Answer::Saved {
            recording: text,
            masked: recording.masked,
            readable,
        })
    }
}

fn no_trial() -> Fault {
    Fault::new(FaultKind::NoTrial, "no profile is on trial")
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
