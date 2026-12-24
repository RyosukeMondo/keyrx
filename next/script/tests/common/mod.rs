//! Scripts from texts instead of files.
#![allow(dead_code)]

use std::sync::Arc;

use keyrx_script::{run, Host, Imported, Importer, Limits, Problem, Script};

/// Files by name.
pub struct Texts(pub Vec<(&'static str, &'static str)>);

impl Importer for Texts {
    fn import(&self, _: &str, path: &str, _: usize) -> Result<Imported, String> {
        let file = self.0.iter().find(|(name, _)| *name == path);
        let (name, text) = file.ok_or_else(|| format!("there is no file \"{path}\""))?;
        Ok(Imported {
            name: (*name).to_owned(),
            text: (*text).to_owned(),
        })
    }
}

pub fn host(files: &[(&'static str, &'static str)]) -> Host {
    Host::only(Arc::new(Texts(files.to_vec())))
}

pub fn with(text: &str, files: &[(&'static str, &'static str)]) -> Result<Script, Problem> {
    run("main.rhai", text, &host(files), &Limits::default())
}

/// `text` between the two calls every rule needs around it, on line 1.
pub fn inside(text: &str) -> Result<Script, Problem> {
    with(&format!("device_start(\"*\"); {text}\ndevice_end();"), &[])
}
