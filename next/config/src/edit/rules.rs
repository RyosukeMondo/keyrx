//! Writes the rules of a keyboard where they belong.

use std::collections::BTreeSet;

use keyrx_engine::{Action, Hold, LayerId, Rule, Term};

use super::block::{case_of, Editor};
use super::layout::Home;
use super::pen::Kind;
use super::places::{place, Section};
use super::EditError;
use crate::write::{self, WriteError};

/// `on`: the layers that a key switches afterwards.
pub fn change_rules(editor: &mut Editor, on: &BTreeSet<LayerId>) -> Result<(), EditError> {
    let (sections, stay) = place(editor)?;
    for stays in stay {
        let section = sections.get(stays.section);
        let Some(section) = section.filter(|s| !s.goes.contains(&stays.entry)) else {
            continue;
        };
        let entries = section.entries(editor);
        if let Some(entry) = entries.and_then(|e| e.list.get(stays.entry)) {
            let done = editor.action(entry, &stays.was, &stays.now);
            done.map_err(EditError::CannotSay)?;
        }
    }
    for section in &sections {
        old_section(editor, section, on)?;
    }
    if sections
        .first()
        .is_some_and(|s| s.entries(editor).is_none())
    {
        new_keys(editor, &sections)?;
    }
    new_sections(editor, &sections)
}

fn lines(editor: &Editor, rules: &[Rule]) -> Result<Vec<(String, String)>, WriteError> {
    let line = |rule: &Rule| {
        let action = write::action(editor.sides.keymap, &rule.action)?;
        Ok((write::title(rule)?, action))
    };
    rules.iter().map(line).collect()
}

fn old_section(
    editor: &mut Editor,
    section: &Section,
    on: &BTreeSet<LayerId>,
) -> Result<(), EditError> {
    let Some(entries) = section.entries(editor) else {
        return Ok(());
    };
    let never = section
        .terms
        .iter()
        .any(|t| matches!(t, Term::Layer(id, true) if !on.contains(id)));
    let empty = section.keys.is_empty() && (never || !section.goes.is_empty());
    let read = editor.sides.read.rules();
    let case = |n: usize| read.get(section.first + n).map(case_of);
    let whole = section.existing.filter(|_| empty);
    if let Some(when) = whole.and_then(|n| editor.at.whens.get(n)) {
        // Conditions for nothing: a layer that no key switches on is a mistake.
        let text = editor.pen.text;
        editor.pen.remove(text.with_space(&when.header), None);
        for ask in &when.asks {
            editor.pen.remove(text.with_comments(&ask.all()), None);
        }
        match &entries.home {
            Home::Header(header) => editor.pen.remove(text.with_space(header), None),
            Home::Braces(name, braces) => {
                let all = name.start..braces.end;
                editor.pen.remove(text.with_comments(&all), None);
                return Ok(());
            }
            Home::Dotted => {}
        }
    }
    editor.take_out(Some(entries), &section.goes, case);
    let new = lines(editor, &section.new).map_err(EditError::CannotSay)?;
    editor.pen.add_entries(entries, &new, &section.goes);
    Ok(())
}

/// `[keyboard.keys]`, where there is none.
fn new_keys(editor: &mut Editor, sections: &[Section]) -> Result<(), EditError> {
    let new = sections.first().map_or(&[][..], |s| &s.new);
    if new.is_empty() {
        return Ok(());
    }
    let new = lines(editor, new).map_err(EditError::CannotSay)?;
    let new: String = new.iter().map(|(n, v)| format!("{n} = {v}\n")).collect();
    let text = editor.pen.text;
    let end = text.section_after(editor.at.head_end(text, true));
    let section = format!("\n[keyboard.keys]\n{new}");
    editor.pen.insert_lines(end, Kind::Table, &section);
    Ok(())
}

fn new_sections(editor: &mut Editor, sections: &[Section]) -> Result<(), EditError> {
    let text = editor.pen.text;
    for section in sections.iter().filter(|s| s.is_new()) {
        let mut out = String::from("[[keyboard.when]]\n");
        write::write_terms(&mut out, editor.sides.keymap, &section.terms)
            .map_err(EditError::CannotSay)?;
        out.push_str("[keyboard.when.keys]\n");
        for (name, value) in lines(editor, &section.new).map_err(EditError::CannotSay)? {
            out.push_str(&format!("{name} = {value}\n"));
        }
        match editor.at.whens.get((section.order - 1) / 2) {
            Some(next) => {
                let at = text.with_comments(&next.header).start;
                editor.pen.insert_lines(at, Kind::When, &format!("{out}\n"));
            }
            None => {
                let at = text.section_after(editor.at.end(text));
                editor.pen.insert_lines(at, Kind::When, &format!("\n{out}"));
            }
        }
    }
    Ok(())
}

/// The layers that some rule switches on.
pub fn switched<'r>(rules: impl Iterator<Item = &'r Rule>) -> BTreeSet<LayerId> {
    let layer = |rule: &Rule| match rule.action {
        Action::Layer(id)
        | Action::Toggle(id)
        | Action::TapHold {
            hold: Hold::Layer(id),
            ..
        } => Some(id),
        _ => None,
    };
    rules.filter_map(layer).collect()
}
