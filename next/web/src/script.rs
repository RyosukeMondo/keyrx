//! Scripts in the page. Their files come as texts, because a page has none.

use std::collections::BTreeMap;
use std::sync::Arc;

use keyrx_profile::{here, load_text, Form, Imported, Importer, Loaded};
use wasm_bindgen::prelude::wasm_bindgen;

use crate::Lab;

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
fn load(text: &str, files: &str) -> Result<Loaded, String> {
    let files = serde_json::from_str(files).map_err(|e| e.to_string())?;
    let host = here(Arc::new(Texts(files)));
    load_text("script", text, Form::Script, &host).map_err(|problems| {
        let list = problems.iter().map(|p| {
            let (file, line) = (&p.place.file, p.place.line);
            serde_json::json!({ "file": file, "line": line, "message": p.message })
        });
        serde_json::Value::Array(list.collect()).to_string()
    })
}

/// [`crate::problems`] for a script; each has a `"file"`, too.
#[wasm_bindgen]
#[must_use]
pub fn script_problems(script: &str, files: &str) -> String {
    load(script, files).err().unwrap_or_else(|| "[]".into())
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
        let keymap = load(script, files)?.keymap;
        Ok(Self::with(keymap, keyboard, japanese))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::{script_problems, Lab};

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
}
