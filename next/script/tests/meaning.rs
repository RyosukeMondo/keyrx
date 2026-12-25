//! What scripts mean where the old compiler gives no answer to compare with:
//! places, notes, imports and limits.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use common::{host, inside, with};
use keyrx_engine::{Action, Key, RuleId};
use keyrx_script::{run, Limits, Script};

fn places(script: &Script) -> Vec<String> {
    let rules = script.keymap.blocks.first().unwrap().rules().len();
    let ids = (0..u32::try_from(rules).unwrap()).map(RuleId);
    ids.map(|id| script.places.of(0, id).unwrap().to_string())
        .collect()
}

#[test]
fn a_rule_is_where_its_call_is() {
    let script = with(
        "fn two(a, b) {\n  map(a, \"VK_1\");\n  map(b, \"VK_2\");\n}\ndevice_start(\"*\");\n\
         two(\"A\", \"B\");\nfor k in [\"C\", \"D\"] {\n  map(k, \"VK_3\");\n}\nload(\"more.rhai\");\n\
         import \"lib\" as lib;\nlib::one(\"F\");\nmap(\"G\",\n  \"VK_4\");\ndevice_end();",
        &[
            ("more.rhai", "\nmap(\"E\", \"VK_3\");"),
            ("lib.rhai", "\n\nfn one(k) { map(k, \"VK_5\"); }"),
        ],
    )
    .unwrap();
    let wanted = [
        "main.rhai:2",
        "main.rhai:3",
        "main.rhai:8",
        "main.rhai:8",
        "more.rhai:2",
        "lib.rhai:3",
        "main.rhai:13",
    ];
    assert_eq!(places(&script), wanted);
    let files = ["main.rhai", "more.rhai", "lib.rhai"];
    assert_eq!(script.places.files(), files);
}

#[test]
fn printing_goes_into_the_notes() {
    let script = inside("\nprint(\"hello\");\nprint(42);\ndebug([1, \"a\"]);").unwrap();
    let notes: Vec<_> = script.notes.iter().map(ToString::to_string).collect();
    let wanted = [
        "main.rhai:2: hello",
        "main.rhai:3: 42",
        "main.rhai:4: [1, \"a\"]",
    ];
    assert_eq!(notes, wanted);
    let many = inside("for n in 0..1000 { print(\"x\".to_string() + n); }").unwrap();
    assert_eq!(many.notes.len(), 101);
}

#[test]
fn rules_that_never_apply_are_left_out_and_noted() {
    let script = with(
        "device_start(\"*\");\nwhen_start(\"MD_01\"); map(\"A\", \"VK_B\"); when_end();\n\
         when_start(\"LANG_ja_jp\"); map(\"A\", \"VK_C\"); when_end();\n\
         when_start([]); map(\"A\", \"VK_D\"); when_end();\nmap(\"A\", \"VK_E\");\ndevice_end();\n\
         device_start(\"usb\"); map(\"A\", \"VK_F\"); device_end();\ndevice_start(\"\");\n\
         device_end();",
        &[],
    )
    .unwrap();
    let rules = script.keymap.blocks.first().unwrap().rules();
    assert_eq!((script.keymap.blocks.len(), rules.len()), (1, 1));
    let d = Key::from_name("D").unwrap();
    assert_eq!(rules.first().unwrap().action, Action::Keys(vec![d]));
    let notes: Vec<_> = script.notes.iter().map(ToString::to_string).collect();
    let wanted = [
        "main.rhai:3: no computer reports a language \"ja_jp\", so this block never applies; \
         write it like LANG_ja or LANG_en-US",
        "main.rhai:5: this rule never applies, because the one in line 4 always comes first",
        "main.rhai:7: this block is never used: the one in line 1 takes the same keyboards; put \
         the narrower name first",
        "main.rhai:8: no keyboard has an empty name, so this block is never used",
        "main.rhai:2: no key switches on MD_01, so the rules for it never apply",
    ];
    assert_eq!(notes, wanted);
}

#[test]
fn a_missing_device_end_before_the_next_start_is_noted() {
    let script = with(
        "device_start(\"a\");\nmap(\"A\", \"VK_B\");\ndevice_start(\"b\");\ndevice_end();",
        &[],
    )
    .unwrap();
    assert_eq!(script.keymap.blocks.len(), 2);
    assert_eq!(
        script.notes.first().unwrap().to_string(),
        "main.rhai:1: this device_start is closed by the next one (line 3); write device_end() \
         before it"
    );
}

#[test]
fn try_catches_a_refused_call_but_not_a_broken_block_or_a_limit() {
    let caught = "try { map(\"Nokey\", \"VK_A\"); } catch (e) { print(e); }";
    let script = inside(caught).unwrap();
    let note = script.notes.first().unwrap().message.clone();
    assert_eq!(note, "there is no key \"Nokey\"");
    for wrong in [
        "try { when_start(\"MD_00\"); when_start(\"MD_01\"); } catch {}",
        "try { when_start(\"MD_00\"); device_end(); } catch {}",
        "try { loop {} } catch {}",
        "try { load(\"endless.rhai\"); } catch {}",
    ] {
        let text = format!("device_start(\"*\"); {wrong}");
        assert!(
            with(&text, &[("endless.rhai", "loop {}")]).is_err(),
            "{wrong}"
        );
    }
    // A mistake in a loaded file that was caught does not lend its place.
    let text = "try { load(\"a.rhai\"); } catch {}\n\nmap(\"X\", \"VK_Y\");";
    let problem = with(text, &[("a.rhai", "map(\"X\", \"VK_Y\");")]).unwrap_err();
    assert_eq!(problem.place.line, 3);
    assert_eq!(problem.place.file, "main.rhai");
}

#[test]
fn loaded_files_share_the_steps() {
    let text = "for n in 0..50 { load(\"some.rhai\"); }";
    let files = [("some.rhai", "let a = 0; for n in 0..100000 { a += 1; }")];
    let problem = with(text, &files).unwrap_err();
    assert!(problem.message.contains("steps"), "{problem}");
}

#[test]
fn time_and_memory_are_asked_for() {
    let limits = Limits::default();
    let calls = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&calls);
    let mut slow = host(&[]);
    slow.clock = Some(Arc::new(move || {
        Duration::from_secs(count.fetch_add(1, Ordering::Relaxed) as u64)
    }));
    let text = "let n = 0;\nloop { n += 1; }";
    let problem = run("main.rhai", text, &slow, &limits).unwrap_err();
    assert!(
        problem.message.contains("longer than 10 seconds"),
        "{problem}"
    );
    assert_eq!(problem.place.line, 2);
    assert!(calls.load(Ordering::Relaxed) < 15);

    let mut full = host(&[]);
    let used = AtomicUsize::new(500 << 20);
    full.memory = Some(Arc::new(move || used.fetch_add(1 << 20, Ordering::Relaxed)));
    let problem = run("main.rhai", text, &full, &limits).unwrap_err();
    assert!(problem.message.contains("more than 32 MB"), "{problem}");
}

#[test]
fn loaded_files_share_the_depth_of_calls() {
    let deep = |main: u32| {
        let text = format!(
            "fn f(n) {{ if n == 0 {{ load(\"g.rhai\"); }} else {{ f(n - 1); }} }}\nf({main});"
        );
        with(
            &text,
            &[("g.rhai", "fn g(n) { if n > 0 { g(n - 1); } }\ng(60);")],
        )
    };
    assert!(deep(20).is_ok());
    let problem = deep(60).unwrap_err();
    assert!(problem.message.contains("deep"), "{problem}");
}
