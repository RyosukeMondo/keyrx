//! Reads old profiles.

use std::path::Path;

use anyhow::{anyhow, bail, Context, Result};
use keyrx_core::config::ConfigRoot;

/// Reads a `.rhai` source or a compiled `.krx` file.
///
/// # Errors
///
/// When the file cannot be read or is not a valid profile.
pub fn load(path: &Path) -> Result<ConfigRoot> {
    match path.extension().and_then(|e| e.to_str()) {
        Some("rhai") => keyrx_compiler::parser::Parser::new()
            .parse_script(path)
            .map_err(|e| anyhow!("{}: {e}", path.display())),
        Some("krx") => {
            let bytes = keyrx_compiler::serialize::read_krx(path)
                .map_err(|e| anyhow!("{}: {e}", path.display()))?;
            let archived = keyrx_compiler::serialize::deserialize(&bytes)
                .map_err(|e| anyhow!("{}: {e}", path.display()))?;
            rkyv::Deserialize::deserialize(archived, &mut rkyv::Infallible)
                .context("reading the compiled profile")
        }
        _ => bail!("{}: expected a .rhai or .krx file", path.display()),
    }
}
