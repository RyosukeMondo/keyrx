//! The changes in one `[[keyboard]]`.

use std::collections::BTreeSet;

use keyrx_engine::{Action, Block, Hand, Key, Keymap, Micros, Rule, USUAL_CHORD_TIME};
use toml_edit::Value;

use super::layout::{BlockAt, Entries, Entry, Home, Span};
use super::pen::{Case, Kind, Pen};
use crate::change::{keys_of, when_of, DraftBlock, When};
use crate::parse::HANDS;
use crate::write::{self, WriteError};

/// What the keyboard says, and what it shall say.
pub struct Sides<'k> {
    /// As it was read: its rules are in the order of the text.
    pub read: &'k Block,
    pub from: &'k DraftBlock,
    pub to: &'k DraftBlock,
    /// Rules that stay but are tried in another order.
    pub moved: &'k BTreeSet<(Vec<Key>, When)>,
    /// Its layers are those of all rules here.
    pub keymap: &'k Keymap,
}

/// `[[keyboard]]` and all below it, being changed.
pub struct Editor<'e, 't, 'd> {
    pub pen: Pen<'t, 'd>,
    pub at: &'e BlockAt<'d>,
    pub sides: Sides<'e>,
}

impl Editor<'_, '_, '_> {
    pub fn chord_time(&mut self) -> Result<(), WriteError> {
        let (was, now): (Micros, Micros) = (self.sides.from.chord_time, self.sides.to.chord_time);
        if was == now {
            return Ok(());
        }
        let ms = write::millis(now)?.to_string();
        self.setting("chord_within", &ms, now != USUAL_CHORD_TIME);
        Ok(())
    }

    pub fn exact_modifiers(&mut self) {
        let now = self.sides.to.exact_modifiers;
        if self.sides.from.exact_modifiers != now {
            self.setting("exact_modifiers", &now.to_string(), now);
        }
    }

    /// Gives a setting of the keyboard another value; one that is not there is
    /// written if it is `needed`.
    fn setting(&mut self, name: &str, value: &str, needed: bool) {
        let mut settings = self.at.settings.iter();
        if let Some(entry) = settings.find(|e| e.name == name) {
            self.pen.replace(entry.span.clone(), value.to_owned(), None);
        } else if needed {
            let after = self.at.settings.first();
            let after = after.map_or(&self.at.header, |e| &e.key);
            let end = self.at.settings.first().map_or(after.end, |e| e.span.end);
            let indent = self.pen.text.indent(after.start);
            let line = format!("{indent}{name} = {value}\n");
            self.pen
                .insert_lines(self.pen.text.line_end(end), Kind::Entry, &line);
        }
    }

    pub fn hands(&mut self) -> Result<(), WriteError> {
        let (from, to) = (self.sides.from, self.sides.to);
        let of = |block: &DraftBlock, hand: Hand| -> Vec<Key> {
            let own = block.hands.iter().filter(|(_, h)| *h == hand);
            keys_of(own.map(|(k, _)| *k))
        };
        let (mut goes, mut new) = (Vec::new(), Vec::new());
        for (setting, hand) in HANDS {
            let (was, now) = (of(from, hand), of(to, hand));
            if was == now {
                continue;
            }
            let list = self.at.hands.as_ref().map(|h| &h.list);
            let place = list.and_then(|l| l.iter().position(|e| e.name == setting));
            let entry = list.zip(place).and_then(|(l, at)| l.get(at));
            let added: Vec<String> = now
                .iter()
                .filter(|k| !was.contains(k))
                .map(|&k| Ok(write::quoted(write::name(k)?)))
                .collect::<Result<_, WriteError>>()?;
            match (entry, place) {
                (Some(_), Some(place)) if now.is_empty() => goes.push(place),
                (Some(entry), _) => self.hand(entry, &now, &added)?,
                _ => new.push((setting.to_owned(), format!("[{}]", added.join(", ")))),
            }
        }
        self.take_out(self.at.hands.as_ref(), &goes, |_| None);
        if let Some(hands) = &self.at.hands {
            self.pen.add_entries(hands, &new, &goes);
        } else if !new.is_empty() {
            let lines = new.iter().map(|(n, v)| format!("{n} = {v}\n"));
            let lines = format!("\n[keyboard.hands]\n{}", lines.collect::<String>());
            let end = self.at.head_end(self.pen.text, false);
            self.pen
                .insert_lines(self.pen.text.section_after(end), Kind::Table, &lines);
        }
        Ok(())
    }

    /// Changes the keys of one hand.
    fn hand(&mut self, entry: &Entry, now: &[Key], added: &[String]) -> Result<(), WriteError> {
        let key = |v: &Value| v.as_str().and_then(|n| Key::from_name(n.trim()));
        let items = entry.value.as_array().map(|list| {
            let items = list.iter().map(|v| Some((key(v)?, v.span()?)));
            items.collect::<Option<Vec<(Key, Span)>>>()
        });
        let Some(Some(items)) = items else {
            // One name without brackets.
            let names = now.iter().map(|&k| Ok(write::quoted(write::name(k)?)));
            let names = names.collect::<Result<Vec<_>, WriteError>>()?;
            let list = format!("[{}]", names.join(", "));
            self.pen.replace(entry.span.clone(), list, None);
            return Ok(());
        };
        let numbered = items.iter().enumerate();
        let goes = numbered.filter(|(_, (key, _))| !now.contains(key));
        let goes: Vec<usize> = goes.map(|(n, _)| n).collect();
        let items: Vec<Span> = items.into_iter().map(|(_, span)| span).collect();
        self.pen.remove_items(&entry.span, &items, &goes, |_| None);
        self.pen.add_items(&entry.span, &items, &goes, added);
        Ok(())
    }

    /// Removes the entries with the numbers `goes`.
    pub fn take_out(
        &mut self,
        entries: Option<&Entries>,
        goes: &[usize],
        case: impl Fn(usize) -> Option<Case>,
    ) {
        let Some(entries) = entries else { return };
        if let Home::Braces(_, braces) = &entries.home {
            let items: Vec<Span> = entries.list.iter().map(Entry::all).collect();
            self.pen.remove_items(braces, &items, goes, case);
            return;
        }
        for &n in goes {
            if let Some(entry) = entries.list.get(n) {
                let lines = self.pen.text.with_comments(&entry.all());
                self.pen.remove(lines, case(n).as_ref());
            }
        }
    }

    /// Changes what a rule does, and only the options that are different.
    pub fn action(&mut self, entry: &Entry, was: &Rule, now: &Action) -> Result<(), WriteError> {
        let keymap = self.sides.keymap;
        let case = case_of(was);
        let table = entry.value.as_inline_table();
        let alike = |a: &Action, b: &Action| {
            let switch = |a: &Action| matches!(a, Action::Layer(_) | Action::Toggle(_));
            std::mem::discriminant(a) == std::mem::discriminant(b) || (switch(a) && switch(b))
        };
        let Some(table) = table.filter(|_| alike(&was.action, now)) else {
            let old = self.pen.text.get(entry.span.clone());
            let new = quoted_like(old, write::action(keymap, now)?);
            self.pen.replace(entry.span.clone(), new, Some(&case));
            return Ok(());
        };
        let old = write::settings(keymap, &was.action)?;
        let mut new = write::settings(keymap, now)?;
        let mut said: Vec<Entry> = Vec::new();
        for (name, value) in table {
            let key = table.get_key_value(name).and_then(|(key, _)| key.span());
            let (Some(key), Some(span)) = (key, value.span()) else {
                continue;
            };
            let name = name.to_owned();
            said.push(Entry {
                name,
                key,
                span,
                value,
            });
        }
        let mut goes = Vec::new();
        for (n, option) in said.iter().enumerate() {
            let same = new.iter().position(|s| s.name == option.name);
            // `hold` can become `hold_layer`, `layer` `toggle`.
            let other = ["hold", "hold_layer", "layer", "toggle"];
            let instead = other.contains(&option.name.as_str()).then(|| {
                new.iter()
                    .position(|s| other.contains(&s.name) && s.name != option.name)
            });
            let Some(at) = same.or(instead.flatten()) else {
                goes.push(n);
                continue;
            };
            let now = new.remove(at);
            if now.name != option.name {
                self.pen
                    .replace(option.key.clone(), now.name.to_owned(), None);
            }
            let before = old.iter().find(|s| s.name == option.name);
            if before.is_none_or(|b| b.value != now.value || b.name != now.name) {
                let value = quoted_like(self.pen.text.get(option.span.clone()), now.value);
                self.pen.replace(option.span.clone(), value, Some(&case));
            }
        }
        let items: Vec<Span> = said.iter().map(Entry::all).collect();
        let new = new.iter().filter(|s| !s.usual);
        let new: Vec<_> = new.map(|s| format!("{} = {}", s.name, s.value)).collect();
        let rule = |_| Some(case.clone());
        self.pen.remove_items(&entry.span, &items, &goes, rule);
        self.pen.add_items(&entry.span, &items, &goes, &new);
        Ok(())
    }
}

pub fn case_of(rule: &Rule) -> Case {
    (rule.keys().collect(), rule.when.clone())
}

/// Finds a rule however its keys and conditions are written.
pub fn id_of(rule: &Rule) -> (Vec<Key>, When) {
    (keys_of(rule.keys()), when_of(&rule.when))
}

/// `new`, in single quotation marks if `old` was.
fn quoted_like(old: &str, new: String) -> String {
    let inner = new.strip_prefix('"').and_then(|n| n.strip_suffix('"'));
    let plain = |t: &&str| !t.contains(['\'', '\\', '"']) && !t.chars().any(char::is_control);
    match inner.filter(plain) {
        Some(inner) if old.starts_with('\'') && !old.starts_with("'''") => format!("'{inner}'"),
        _ => new,
    }
}
