//! Configurations as text and as JSON, and what can be asked about them.

use keyrx_engine::{Keymap, KEY_NAMES};
use keyrx_journal::telling_keys;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::shape;

pub(crate) fn read(config: &str) -> Result<Keymap, String> {
    keyrx_config::parse(config).map_err(|problems| {
        let list = problems
            .iter()
            .map(|p| serde_json::json!({ "line": p.line, "message": p.message }));
        serde_json::Value::Array(list.collect()).to_string()
    })
}

pub(crate) fn shaped(keymap: &str) -> Result<Keymap, String> {
    let shape = serde_json::from_str(keymap).map_err(|e| e.to_string())?;
    shape::to_keymap(&shape)
}

/// Names of all keys, as JSON.
#[wasm_bindgen]
#[must_use]
pub fn key_names() -> String {
    let names = KEY_NAMES.iter().map(|&(_, name)| name.into());
    serde_json::Value::Array(names.collect()).to_string()
}

/// `[{ "line", "message" }]` for every problem in `config`; empty if it is good.
#[wasm_bindgen]
#[must_use]
pub fn problems(config: &str) -> String {
    read(config).err().unwrap_or_else(|| "[]".into())
}

/// A file as a keymap in JSON, see `shape.rs`.
///
/// # Errors
///
/// The problems in `config`, like [`problems`].
#[wasm_bindgen]
pub fn keymap_of(config: &str) -> Result<String, String> {
    let keymap = read(config)?;
    serde_json::to_string(&shape::from_keymap(&keymap)).map_err(|e| e.to_string())
}

/// A keymap in JSON as a file.
///
/// # Errors
///
/// When a file cannot say it.
#[wasm_bindgen]
pub fn text_of(keymap: &str) -> Result<String, String> {
    keyrx_config::write(&shaped(keymap)?).map_err(|e| e.to_string())
}

/// `[{ "line", "message" }]`: what is allowed in `config` but odd.
///
/// # Errors
///
/// The problems in `config`, like [`problems`].
#[wasm_bindgen]
pub fn notes(config: &str) -> Result<String, String> {
    let notes = keyrx_config::notes(&read(config)?);
    let list = notes
        .iter()
        .map(|p| serde_json::json!({ "line": p.line, "message": p.message }));
    Ok(serde_json::Value::Array(list.collect()).to_string())
}

/// Every value of `do` in a keymap in JSON, so that a screen can check that it
/// has words for each.
#[wasm_bindgen]
#[must_use]
pub fn action_kinds() -> String {
    serde_json::Value::Array(shape::KINDS.iter().map(|&k| k.into()).collect()).to_string()
}

/// Keys that can type something and stay readable in a masked recording.
///
/// # Errors
///
/// When `keymap` is not a keymap in JSON.
#[wasm_bindgen]
pub fn readable_keys(keymap: &str) -> Result<String, String> {
    let keys = telling_keys(&shaped(keymap)?);
    let names = keys.iter().filter_map(|k| k.name()).map(Into::into);
    Ok(serde_json::Value::Array(names.collect()).to_string())
}

/// Whether the rules for `pattern` are for a keyboard called `name`. The first
/// block that fits is the only one a keyboard gets.
#[wasm_bindgen]
#[must_use]
pub fn fits(name: &str, pattern: &str) -> bool {
    keyrx_engine::matches_pattern(name, pattern)
}
