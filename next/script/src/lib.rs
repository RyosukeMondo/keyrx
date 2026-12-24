//! Configuration as a Rhai script, for people who want loops and functions.
//!
//! ```rhai
//! device_start("*");
//! for n in 1..=4 { map("Num" + n, "VK_F" + n); }
//! device_end();
//! ```
//!
//! [`run`] runs a script and gives the [`keyrx_engine::Keymap`] it describes,
//! with the file and line of the call that made each rule. A script sees no
//! clock, chance, network or file, except files it loads through the
//! [`Importer`]. The functions are described in `docs/rebuild/25-scripts.md`.
#![forbid(unsafe_code)]

pub mod limits;
mod place;

pub use limits::{Host, Imported, Importer, Limits, NoFiles};
pub use place::{Place, Places, Problem};

/// What the name of a script ends in, without the dot.
pub const FILE_ENDING: &str = "rhai";

/// The result of a script.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Script {
    pub keymap: keyrx_engine::Keymap,
    pub places: Places,
    /// What the script printed, and rules that can never apply.
    pub notes: Vec<Problem>,
}

/// Runs the script `text`, called `name` in messages.
///
/// # Errors
///
/// What is wrong first; a script stops there.
pub fn run(name: &str, text: &str, host: &Host, limits: &Limits) -> Result<Script, Problem> {
    let _ = (text, host, limits);
    Err(Problem {
        place: Place {
            file: name.to_owned(),
            line: 0,
        },
        message: "scripts are not built yet".into(),
    })
}
