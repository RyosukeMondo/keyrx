//! The tests for the Windows VM are scripts, and a script passes easily when
//! nothing happens. So each has to fail where keyrx does nothing.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

use std::process::Command;

#[test]
fn no_vm_test_passes_without_keyrx() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/vm-tests/without-keyrx/run.sh");
    let output = Command::new(script).output().unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}");
}

#[test]
fn a_run_of_all_leaves_no_test_out() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/vm-tests");
    let run = std::fs::read_to_string(format!("{folder}/run.sh")).unwrap();
    let order = run.lines().find_map(|l| l.strip_prefix("order='")).unwrap();
    let mut order: Vec<&str> = order.trim_end_matches('\'').split_whitespace().collect();
    order.sort_unstable();
    let names = std::fs::read_dir(folder).unwrap();
    let names = names.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    let mut there: Vec<String> = names
        .filter(|name| name.starts_with(|c: char| c.is_ascii_digit()))
        .map(|name| name.chars().take(2).collect())
        .collect();
    there.sort_unstable();
    assert_eq!(order, there);
}
