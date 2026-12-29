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

mod api;
mod bounded;
mod compile;
mod conditions;
mod dropped;
mod errors;
mod exact;
mod extras;
mod finish;
pub mod limits;
mod lines;
mod names;
mod place;
mod printing;
mod run;
mod state;
mod usage;

pub use limits::{Host, Imported, Importer, Limits, NoFiles};
pub use place::{Place, Places, Problem};
pub use usage::functions;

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

/// The stack a script gets. It bounds how deep values can be nested, together
/// with the limit of memory; see `docs/rebuild/25-scripts.md`.
pub const STACK_BYTES: usize = 256 * 1024 * 1024;

/// Runs the script `text`, called `name` in messages.
///
/// It runs in a thread of its own with a known stack, except in a browser,
/// which has no threads.
///
/// # Errors
///
/// What is wrong first; a script stops there.
pub fn run(name: &str, text: &str, host: &Host, limits: &Limits) -> Result<Script, Problem> {
    if cfg!(target_family = "wasm") {
        return run::run_here(name, text, host, limits);
    }
    let broken = |message: &str| Problem {
        place: Place {
            file: name.to_owned(),
            line: 0,
        },
        message: message.to_owned(),
    };
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("script".into())
            .stack_size(STACK_BYTES)
            .spawn_scoped(scope, || run::run_here(name, text, host, limits))
            .map_err(|e| broken(&format!("the script cannot be started: {e}")))?
            .join()
            .unwrap_or_else(|_| {
                Err(broken(
                    "the script made the script language itself fail; please report this script",
                ))
            })
    })
}
