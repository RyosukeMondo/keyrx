//! The program never writes over a file.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn convert(profile: &Path, out: &Path) -> (bool, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_keyrx-migrate"));
    command.args(["convert", "--events", "1000"]).arg(profile);
    let output = command.arg("--out").arg(out).output().unwrap();
    let said = String::from_utf8(output.stderr).unwrap();
    (output.status.success(), said)
}

#[test]
fn a_script_is_never_replaced() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("command");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let script = folder.join("a.rhai");
    let text = "device_start(\"*\");\nmap(\"A\", \"VK_B\");\ndevice_end();\n";
    std::fs::write(&script, text).unwrap();
    let new = folder.join("a.toml");
    let (done, said) = convert(&script, &new);
    assert!(done, "{said}");
    let written = std::fs::read_to_string(&new).unwrap();
    for out in [&script, &new] {
        let (done, said) = convert(&script, out);
        assert!(!done && said.contains("already exists"), "{said}");
    }
    let (done, said) = convert(&script, &folder.join("b.rhai"));
    assert!(!done && said.contains("end differently"), "{said}");
    assert!(!folder.join("b.rhai").exists());
    assert_eq!(std::fs::read_to_string(&script).unwrap(), text);
    assert_eq!(std::fs::read_to_string(&new).unwrap(), written);
}
