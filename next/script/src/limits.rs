//! How much a script may use.

use std::sync::Arc;
use std::time::Duration;

/// Bounds for one run. The first group gives the same answer on every machine;
/// time and memory are only the last resort, for what the others cannot see.
#[derive(Clone, Debug)]
pub struct Limits {
    /// Steps of the script and all files it loads together. Reading a file
    /// costs one step per byte and [`FILE_STEPS`] more.
    pub steps: u64,
    /// Rules and blocks of conditions together.
    pub rules: usize,
    /// Bytes of one file.
    pub file_bytes: usize,
    pub time: Duration,
    /// Bytes that may be in use more than at the start.
    pub memory: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            steps: 2_500_000,
            rules: keyrx_config::MOST_RULES,
            file_bytes: 256 * 1024,
            time: Duration::from_secs(10),
            memory: 32 * 1024 * 1024,
        }
    }
}

/// What opening one more file costs, in steps.
pub const FILE_STEPS: u64 = 2_000;
/// Files loading files.
pub const FILES_DEEP: usize = 16;
/// The same for `import`, which starts counting function calls again.
pub const IMPORTS_DEEP: usize = 4;
/// Functions calling functions, over all loaded files.
pub const CALLS_DEEP: usize = 100;
/// Brackets in brackets.
pub const EXPRESSION_DEEP: usize = 100;
/// Bytes of one text, and of all texts in one list together.
pub const TEXT_BYTES: usize = 64 * 1024;
/// Entries of one list, with the lists in it.
pub const LIST_ENTRIES: usize = 10_000;
/// Entries of one object map, with the maps in it.
pub const MAP_ENTRIES: usize = 4_000;
/// Bytes that one `pad` may fill with copies.
pub const COPIES_BYTES: usize = 4 * 1024 * 1024;
pub const VARIABLES: usize = 1_000;
pub const FUNCTIONS: usize = 1_000;
/// Bytes of the names of all `device_start` together.
pub const DEVICE_NAME_BYTES: usize = 100 * 1024;
/// Bytes of the names in the conditions of all rules together; every rule has
/// those of its block.
pub const NAME_BYTES: usize = 8 * 1024 * 1024;
/// Bytes of the constants of a file, counted again for every use.
pub const CONSTANT_BYTES: u64 = 4 * 1024 * 1024;
/// Blocks times statements of a file: 3 seconds to read it.
pub const BLOCK_WORK: u64 = 200_000_000;
/// The part of it that costs as much as a step.
pub const STEP_WORK: u64 = 200;
/// Blocks for keyboards.
pub const DEVICES: usize = keyrx_config::MOST_KEYBOARDS;
/// Conditions of one block, without repetitions.
pub const CONDITIONS: usize = 16;
/// Notes kept from `print` and `debug`, and bytes of each.
pub const PRINTS: usize = 100;
pub const PRINT_BYTES: usize = 500;

/// The outside world a script runs in. It cannot see any of it.
#[derive(Clone)]
pub struct Host {
    /// Finds the files that `load` and `import` ask for.
    pub importer: Arc<dyn Importer>,
    /// Time since any fixed moment; `None`: no limit by time.
    pub clock: Option<Arc<dyn Fn() -> Duration + Send + Sync>>,
    /// Bytes in use by this process; `None`: no limit by memory.
    pub memory: Option<Arc<dyn Fn() -> usize + Send + Sync>>,
}

impl Host {
    /// Neither clock nor memory gauge: the same everywhere, for tests.
    #[must_use]
    pub fn only(importer: Arc<dyn Importer>) -> Self {
        Self {
            importer,
            clock: None,
            memory: None,
        }
    }
}

/// A file found by an [`Importer`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Imported {
    /// Names the file in messages; the same file must always get the same
    /// name, because a file that loads itself is found by it.
    pub name: String,
    pub text: String,
}

/// Gives the text of files that a script loads.
pub trait Importer: Send + Sync {
    /// The file called `path` in the script `from` (a name given earlier, or
    /// the name of the profile).
    ///
    /// # Errors
    ///
    /// One sentence saying why there is none.
    fn import(&self, from: &str, path: &str, most_bytes: usize) -> Result<Imported, String>;
}

/// No other files.
pub struct NoFiles;

impl Importer for NoFiles {
    fn import(&self, _: &str, path: &str, _: usize) -> Result<Imported, String> {
        Err(format!(
            "\"{path}\" cannot be loaded, because other files are not available here"
        ))
    }
}
