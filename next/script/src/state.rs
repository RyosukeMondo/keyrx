//! What a script has said so far.

use std::collections::BTreeMap;

use keyrx_engine::{Action, Hand, Key, Micros, Term};

use crate::limits::{Limits, DEVICES, DEVICE_NAME_BYTES, NAME_BYTES, PRINTS, PRINT_BYTES};
use crate::names;
use crate::place::{At, Place, Problem};

/// Why a call was refused.
#[derive(Clone, Debug)]
pub enum Refused {
    /// Something is wrong with this call; a script may `try` it.
    Call(String),
    /// The script cannot go on, not even with `try`: afterwards nobody could
    /// say which block a rule belongs to, or a limit is reached. The place is
    /// that of the mistake if it is not this call.
    Script(String, Option<At>),
}

impl From<String> for Refused {
    fn from(message: String) -> Self {
        Self::Call(message)
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub key: Key,
    /// For a chord: the other keys.
    pub with: Vec<Key>,
    /// Layers have the numbers of [`crate::names`] here.
    pub action: Action,
    pub at: At,
}

/// Rules under one condition.
#[derive(Clone, Debug)]
pub struct Conditional {
    pub when: Vec<Term>,
    pub entries: Vec<Entry>,
    pub at: At,
    /// The function that opened it.
    pub opened: &'static str,
}

#[derive(Clone, Debug)]
pub enum Item {
    Always(Entry),
    When(Conditional),
}

#[derive(Clone, Debug)]
pub struct Device {
    pub pattern: String,
    pub items: Vec<Item>,
    pub settings: Settings,
    pub at: At,
}

/// What is true for the whole keyboard, and where it was said.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    /// Keys not typed with the usual hand.
    pub hands: Vec<(Key, Hand, At)>,
    /// Time for the keys of a chord.
    pub chord_time: Option<(Micros, At)>,
    /// Each key has only its own modifiers and those the user holds.
    pub exact: Option<At>,
}

/// The same for the same keys in any order.
pub fn sorted(keys: impl Iterator<Item = Key>) -> Vec<Key> {
    let mut keys: Vec<Key> = keys.collect();
    keys.sort_unstable();
    keys
}

#[derive(Debug)]
pub struct State {
    pub limits: Limits,
    pub files: Vec<String>,
    pub devices: Vec<Device>,
    pub notes: Vec<Problem>,
    device: Option<Device>,
    block: Option<Conditional>,
    /// Keys with a rule at the top of the open device, and in the open block.
    taken: [BTreeMap<Vec<Key>, At>; 2],
    rules: usize,
    /// Bytes of the names of devices, of the open block, and of all rules.
    device_names: usize,
    block_names: usize,
    rule_names: usize,
    printed: usize,
}

impl State {
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            files: Vec::new(),
            devices: Vec::new(),
            notes: Vec::new(),
            device: None,
            block: None,
            taken: Default::default(),
            rules: 0,
            device_names: 0,
            block_names: 0,
            rule_names: 0,
            printed: 0,
        }
    }

    /// The number of a file, new or known.
    pub fn file(&mut self, name: &str) -> u16 {
        let at = self.files.iter().position(|f| f == name);
        let at = at.unwrap_or_else(|| {
            self.files.push(name.to_owned());
            self.files.len() - 1
        });
        u16::try_from(at).unwrap_or(u16::MAX)
    }

    pub fn place(&self, at: At) -> Place {
        Place {
            file: self
                .files
                .get(usize::from(at.file))
                .cloned()
                .unwrap_or_default(),
            line: at.line,
        }
    }

    /// "line 3", or "other.rhai:3" seen from another file.
    pub fn seen_from(&self, at: At, from: At) -> String {
        if at.file == from.file && at.line > 0 {
            format!("line {}", at.line)
        } else {
            self.place(at).to_string()
        }
    }

    pub fn start_device(&mut self, pattern: &str, at: At) -> Result<(), Refused> {
        if let Some(open) = &self.device {
            let text = format!(
                "this device_start is closed by the next one ({}); write device_end() before it",
                self.seen_from(at, open.at)
            );
            self.check_block_closed("device_start", at)?;
            self.note(open_place(&self.device), text);
            self.devices.extend(self.device.take());
        }
        let same = |d: &&Device| d.pattern.to_lowercase() == pattern.to_lowercase();
        if let Some(first) = self.devices.iter().find(same) {
            let text = format!(
                "device_start(\"{}\") is already in {}, and a keyboard only uses the first; put \
                 the rules in that block",
                names::short(pattern),
                self.seen_from(first.at, at)
            );
            return Err(Refused::Call(text));
        }
        if self.devices.len() >= DEVICES {
            let text = format!("a profile may have up to {DEVICES} device_start blocks");
            return Err(Refused::Script(text, None));
        }
        self.device_names += pattern.len();
        if self.device_names > DEVICE_NAME_BYTES {
            let text = format!(
                "the names of all device_start may have up to {} KB together",
                DEVICE_NAME_BYTES / 1024
            );
            return Err(Refused::Script(text, None));
        }
        self.taken = Default::default();
        self.device = Some(Device {
            pattern: pattern.to_owned(),
            items: Vec::new(),
            settings: Settings::default(),
            at,
        });
        Ok(())
    }

    pub fn end_device(&mut self, at: At) -> Result<(), Refused> {
        self.check_block_closed("device_end", at)?;
        let Some(device) = self.device.take() else {
            let text = "there is no device_start() that this device_end() could close";
            return Err(Refused::Call(text.into()));
        };
        self.devices.push(device);
        Ok(())
    }

    fn check_block_closed(&self, before: &str, at: At) -> Result<(), Refused> {
        let Some(open) = &self.block else {
            return Ok(());
        };
        let text = format!(
            "this {} is never closed; add {}() before the {before} in {}",
            open.opened,
            end_of(open.opened),
            self.seen_from(at, open.at)
        );
        Err(Refused::Script(text, Some(open.at)))
    }

    pub fn start_block(
        &mut self,
        opened: &'static str,
        when: Vec<Term>,
        at: At,
    ) -> Result<(), Refused> {
        if self.device.is_none() {
            return Err(outside(opened));
        }
        if let Some(open) = &self.block {
            let text = format!(
                "this {} is still open when {} starts another; add {}() before that, or ask for \
                 both at once: when_start([\"MD_00\", \"LK_00\"])",
                open.opened,
                self.seen_from(at, open.at),
                end_of(open.opened),
            );
            return Err(Refused::Script(text, Some(open.at)));
        }
        self.count()?;
        let [_, inside] = &mut self.taken;
        inside.clear();
        self.block_names = when.iter().map(name_bytes).sum();
        self.block = Some(Conditional {
            when,
            entries: Vec::new(),
            at,
            opened,
        });
        Ok(())
    }

    /// One more rule or block of conditions.
    fn count(&mut self) -> Result<(), Refused> {
        self.rules += 1;
        if self.rules <= self.limits.rules {
            return Ok(());
        }
        let text = format!(
            "the script makes more than {} rules and blocks, the most a profile may have",
            self.limits.rules
        );
        Err(Refused::Script(text, None))
    }

    pub fn end_block(&mut self, name: &str) -> Result<(), Refused> {
        match (&mut self.device, self.block.take()) {
            (Some(device), Some(block)) => {
                device.items.push(Item::When(block));
                Ok(())
            }
            _ => {
                let start = name.replace("_end", "_start");
                let text = format!("there is no {start}() that this {name}() could close");
                Err(Refused::Call(text))
            }
        }
    }

    /// The settings of the open device; they are for all its rules, so they
    /// cannot stand under a condition.
    pub fn settings(&mut self, func: &str, at: At) -> Result<&mut Settings, Refused> {
        if let Some(open) = &self.block {
            let text = format!(
                "{func}() is for the whole keyboard; write it before the {} in {}",
                open.opened,
                self.seen_from(open.at, at)
            );
            return Err(Refused::Call(text));
        }
        let device = self.device.as_mut().ok_or_else(|| outside(func))?;
        Ok(&mut device.settings)
    }

    /// Adds a rule to the open block.
    pub fn rule(&mut self, func: &str, key: Key, action: Action, at: At) -> Result<(), Refused> {
        self.rule_for(func, vec![key], action, at)
    }

    /// Adds a rule for `keys`: one, or a chord.
    pub fn rule_for(
        &mut self,
        func: &str,
        keys: Vec<Key>,
        action: Action,
        at: At,
    ) -> Result<(), Refused> {
        if self.device.is_none() {
            return Err(outside(func));
        }
        let [top, inside] = &self.taken;
        let taken = if self.block.is_some() { inside } else { top };
        let known = sorted(keys.iter().copied());
        if let Some(first) = taken.get(&known) {
            let names: Vec<_> = keys.iter().filter_map(|k| k.name()).collect();
            let names = names.join("+");
            return Err(Refused::Call(if *first == at {
                format!(
                    "{names} already has a rule in this block, made by this same line before; a \
                     loop or function gives it the same key again"
                )
            } else {
                format!(
                    "{names} already has a rule in this block ({}); remove one of the two",
                    self.seen_from(*first, at)
                )
            }));
        }
        self.count()?;
        if self.block.is_some() {
            self.rule_names += self.block_names;
        }
        if self.rule_names > NAME_BYTES {
            let text = format!(
                "the names in the conditions of all rules need more than {} MB",
                NAME_BYTES / 1024 / 1024
            );
            return Err(Refused::Script(text, None));
        }
        let [top, inside] = &mut self.taken;
        let mut keys = keys.into_iter();
        let Some(key) = keys.next() else {
            return Ok(());
        };
        let entry = Entry {
            key,
            with: keys.collect(),
            action,
            at,
        };
        match (&mut self.block, &mut self.device) {
            (Some(block), _) => {
                inside.insert(known, at);
                block.entries.push(entry);
            }
            (None, Some(device)) => {
                top.insert(known, at);
                device.items.push(Item::Always(entry));
            }
            (None, None) => {}
        }
        Ok(())
    }

    /// Whether everything is closed at the end of the script.
    pub fn check_end(&self) -> Result<(), (String, At)> {
        if let Some(open) = &self.block {
            let end = end_of(open.opened);
            let text = format!("this {} is never closed; add {end}()", open.opened);
            return Err((text, open.at));
        }
        match &self.device {
            Some(open) => Err((
                "this device_start is never closed; add device_end() after its last rule".into(),
                open.at,
            )),
            None => Ok(()),
        }
    }

    pub fn note(&mut self, at: At, message: String) {
        let place = self.place(at);
        self.notes.push(Problem { place, message });
    }

    /// Keeps what the script printed, as far as there is room.
    pub fn print(&mut self, at: At, text: &str) {
        self.printed += 1;
        if self.printed > PRINTS {
            if self.printed == PRINTS + 1 {
                self.note(
                    at,
                    format!("only the first {PRINTS} lines printed are shown"),
                );
            }
            return;
        }
        let end = (0..=PRINT_BYTES.min(text.len()))
            .rev()
            .find(|&end| text.is_char_boundary(end));
        let text = text.get(..end.unwrap_or(0)).unwrap_or_default();
        self.note(at, text.to_owned());
    }
}

fn name_bytes(term: &Term) -> usize {
    match term {
        Term::Device(name) | Term::Language(name, _) => name.len(),
        Term::App(names, _) => names.iter().map(String::len).sum(),
        _ => 0,
    }
}

fn open_place(device: &Option<Device>) -> At {
    device.as_ref().map(|d| d.at).unwrap_or_default()
}

fn end_of(opened: &str) -> String {
    opened.replace("_start", "_end")
}

fn outside(func: &str) -> Refused {
    let text = format!(
        "{func}() must stand between device_start() and device_end(), which say for which \
         keyboards it is"
    );
    Refused::Call(text)
}
