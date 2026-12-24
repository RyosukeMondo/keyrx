//! Scripts in the page. Their files come as texts, because a page has none.

use std::collections::BTreeMap;
use std::sync::Arc;

use keyrx_profile::{
    editable_copy, here, load_text, numbered, Form, Imported, Importer, Loaded, Problem,
};
use serde_json::{json, Value};
use wasm_bindgen::prelude::wasm_bindgen;

use crate::{shape, Lab};

/// Name and text of the files a script may load.
struct Texts(BTreeMap<String, String>);

impl Importer for Texts {
    fn import(&self, _: &str, path: &str, _: usize) -> Result<Imported, String> {
        let text = self.0.get(path);
        let text = text.ok_or_else(|| format!("there is no file \"{path}\" here"))?;
        Ok(Imported {
            name: path.to_owned(),
            text: text.clone(),
        })
    }
}

/// `files` is JSON: `{ "stdlib.rhai": "its text" }`.
fn load(name: &str, text: &str, files: &str) -> Result<Loaded, String> {
    let files = serde_json::from_str(files).map_err(|e| e.to_string())?;
    let host = here(Arc::new(Texts(files)));
    load_text(name, text, Form::Script, &host).map_err(|problems| list(&problems).to_string())
}

/// `[{ "file", "line", "message" }]`.
#[must_use]
pub fn list(problems: &[Problem]) -> Value {
    let one =
        |p: &Problem| json!({ "file": p.place.file, "line": p.place.line, "message": p.message });
    Value::Array(problems.iter().map(one).collect())
}

/// What a screen shows of a script: `keymap` as in `shape.rs`, the place of
/// each of its rules in the same order, the notes, and `copy`, the text of a
/// settings file that does the same. The shell of the app gives the same.
///
/// # Errors
///
/// When a settings file cannot say it.
pub fn shown(loaded: &Loaded, name: &str) -> Result<Value, String> {
    let (_, places) = numbered(&loaded.keymap, &loaded.places);
    let places = places
        .iter()
        .map(|p| json!({ "file": p.file, "line": p.line }));
    Ok(json!({
        "keymap": shape::from_keymap(&loaded.keymap),
        "places": places.collect::<Vec<_>>(),
        "notes": list(&loaded.notes),
        "copy": editable_copy(loaded, name).map_err(|e| e.to_string())?,
    }))
}

/// Runs the script `text` from the file `name`; the result is JSON, see
/// [`shown`].
///
/// # Errors
///
/// The problems in the script, like [`script_problems`].
#[wasm_bindgen]
pub fn run_script(name: &str, text: &str, files: &str) -> Result<String, String> {
    let loaded = load(name, text, files)?;
    let shown = shown(&loaded, name).map_err(|message| {
        let problem = json!([{ "file": name, "line": 0, "message": message }]);
        problem.to_string()
    })?;
    Ok(shown.to_string())
}

/// [`crate::problems`] for a script; each has a `"file"`, too.
#[wasm_bindgen]
#[must_use]
pub fn script_problems(script: &str, files: &str) -> String {
    load("script", script, files)
        .err()
        .unwrap_or_else(|| "[]".into())
}

#[wasm_bindgen]
impl Lab {
    /// Starts with a script instead of a settings file.
    ///
    /// # Errors
    ///
    /// The problems in the script, like [`script_problems`].
    pub fn of_script(
        script: &str,
        files: &str,
        keyboard: &str,
        japanese: bool,
    ) -> Result<Lab, String> {
        let keymap = load("script", script, files)?.keymap;
        Ok(Self::with(keymap, keyboard, japanese))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::{run_script, script_problems, Lab};

    #[test]
    fn a_script_with_a_file_types_like_a_settings_file() {
        let script = "device_start(\"*\"); load(\"a.rhai\"); device_end();";
        let files = r#"{"a.rhai": "map(\"A\", \"VK_B\");"}"#;
        assert_eq!(script_problems(script, files), "[]");
        let mut lab = Lab::of_script(script, files, "k", false).unwrap();
        assert_eq!(lab.key(1.0, "A", true).unwrap(), r#"[["B",true]]"#);
        let wrong = script_problems(script, r#"{"a.rhai": "\nmap();"}"#);
        assert!(wrong.contains(r#""file":"a.rhai","line":2"#), "{wrong}");
    }

    #[test]
    fn a_screen_gets_rules_with_places_and_a_copy() {
        let script = "device_start(\"*\");\nfor k in [\"A\", \"B\"] {\nmap(k, \"VK_C\");\n}\nload(\"a.rhai\");\ndevice_end();";
        let shown =
            run_script("my.rhai", script, r#"{"a.rhai": "map(\"D\", \"VK_E\");"}"#).unwrap();
        let shown: serde_json::Value = serde_json::from_str(&shown).unwrap();
        let place = |file: &str, line: u32| serde_json::json!({ "file": file, "line": line });
        let places = [place("my.rhai", 3), place("my.rhai", 3), place("a.rhai", 1)];
        assert_eq!(shown["places"], serde_json::json!(places));
        assert_eq!(shown["keymap"]["keyboards"][0]["rules"][2]["key"], "D");
        let copy = shown["copy"].as_str().unwrap();
        assert!(copy.starts_with("# Made from the script my.rhai"), "{copy}");
        let again = crate::keymap_of(copy).unwrap();
        assert!(again.contains("\"key\":\"D\""), "{again}");
        let wrong = run_script("my.rhai", "map(", "{}").unwrap_err();
        assert!(wrong.contains(r#""file":"my.rhai","line":1"#), "{wrong}");
    }
}
