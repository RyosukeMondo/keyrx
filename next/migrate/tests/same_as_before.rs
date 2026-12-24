//! The two engines send the same keys, for the shipped layouts and for
//! made-up ones. `keyrx-migrate fuzz` does the same for much longer.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::sync::Arc;

use keyrx_migrate::random::{config, Random};
use keyrx_migrate::{check::check, convert, load};

#[test]
fn shipped_layouts() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut seen = 0;
    for entry in std::fs::read_dir(examples).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "rhai") {
            let old = load(&path).unwrap();
            let text = keyrx_config::write(&convert(&old).keymap).unwrap();
            let new = Arc::new(keyrx_config::parse(&text).unwrap());
            let report = check(&old, &new, 7, 40_000);
            assert!(report.differences.is_empty(), "{path:?} {report:?}");
            assert!(report.events > 1_000, "{path:?}");
            seen += 1;
        }
    }
    assert!(seen >= 9);
}

#[test]
fn made_up_layouts() {
    let (mut streams, mut whole) = (0, 0);
    for seed in 0..300 {
        let old = config(&mut Random(seed));
        let text = keyrx_config::write(&convert(&old).keymap).unwrap();
        let new = Arc::new(keyrx_config::parse(&text).unwrap());
        let report = check(&old, &new, seed << 16, 4_000);
        assert!(report.differences.is_empty(), "seed {seed} {report:?}");
        streams += report.streams;
        whole += report.whole;
    }
    assert!(whole * 10 > streams * 9, "{whole} of {streams} to the end");
}
