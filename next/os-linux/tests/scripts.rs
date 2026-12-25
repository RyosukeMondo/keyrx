//! A profile can be a script, and a script can be hostile. Whatever it does,
//! typing goes on in time with the profile that was in use.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod pretend;

use std::process::Stdio;
use std::time::{Duration, Instant};

use pretend::service::{rules, Service, KEYRX};
use pretend::{pause, wait_until, Pretend, Seen};

/// Name and text.
const HOSTILE: [(&str, &str); 4] = [
    ("endless", "loop { }"),
    (
        "sorts",
        "let l = []; for i in 0..9999 { l.push(9999 - i); } loop { l.sort(); l.reverse(); }",
    ),
    (
        "memory",
        "let f = [\"x\"]; f[0].pad(60000, 'x'); loop { let a = f; f = || a; }",
    ),
    (
        "closures",
        "let f = || 1; loop { let a = f; f = || a.call() + a.call(); }",
    ),
];

const FORM: &str = "rhai";

/// The most memory it ever used, in kB.
fn memory(of: i32) -> u64 {
    let text = std::fs::read_to_string(format!("/proc/{of}/status")).unwrap();
    let line = text.lines().find(|l| l.starts_with("VmHWM")).unwrap();
    line.split_whitespace().nth(1).unwrap().parse().unwrap()
}

fn children(of: i32) -> usize {
    let tasks = std::fs::read_dir(format!("/proc/{of}/task")).unwrap();
    let text = tasks.map(|t| std::fs::read_to_string(t.unwrap().path().join("children")));
    text.map(|t| t.unwrap_or_default().split_whitespace().count())
        .sum()
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_script_is_a_profile_and_its_mistakes_have_lines() {
    let mut k = Pretend::new("script");
    let service = Service::start(&k, &rules("A = \"B\""));
    let good = "device_start(\"*\");\nfor k in [\"A\", \"D\"] {\n  map(k, \"VK_C\");\n}\n\
                load(\"part.rhai\");\ndevice_end();";
    service.file(&format!("good.{FORM}"), good);
    // The same line as in the other file.
    service.file("part.rhai", "\n\nmap(\"S\", \"VK_C\");");
    service.file(
        &format!("bad.{FORM}"),
        "device_start(\"*\");\nmap(\"Q\", \"VK_Escpae\");",
    );
    let mut out = service.output();
    let bad = service.ask(&["profiles", "use", "bad"]);
    let bad: serde_json::Value = serde_json::from_slice(&bad.stdout).unwrap();
    let place = &bad["error"]["problems"][0]["place"];
    assert_eq!(place["file"], format!("bad.{FORM}"), "{bad}");
    assert_eq!(place["line"], 2);
    k.tap("A");
    out.expect("+B -B");
    service.use_and_keep("good");
    let mut recording = service.record(&mut k);
    k.tap("A");
    k.tap("S");
    out.expect("+C -C +C -C");
    let why = recording.ok("why --all-keys");
    for (at, file) in ["good.rhai", "part.rhai"].into_iter().enumerate() {
        let place = &why["places"][at];
        assert_eq!(place["file"], file, "{why}");
        assert_eq!(place["line"], 3);
    }
}

#[test]
#[ignore = "needs /dev/uinput: scripts/uinput-tests.sh"]
fn a_hostile_script_does_not_disturb_typing() {
    let mut k = Pretend::new("hostile");
    let options = ["--load-ms", "1500"];
    let service = Service::with(KEYRX.as_ref(), &k, &rules("A = \"B\""), &options);
    let worker = service.worker();
    let before = memory(worker.as_raw());
    let mut out = service.output();
    for (name, script) in HOSTILE {
        service.file(&format!("{name}.{FORM}"), script);
        let mut client = service.command(&["profiles", "use", name]);
        let mut client = client.stdout(Stdio::null()).spawn().unwrap();
        let (start, mut late, mut taps, mut apart) = (Instant::now(), Vec::new(), 0, false);
        while client.try_wait().unwrap().is_none() {
            assert!(
                start.elapsed() < Duration::from_secs(4),
                "{name} has no end"
            );
            let written = std::time::SystemTime::now();
            k.tap("A");
            taps += 1;
            apart |= children(worker.as_raw()) > 0;
            wait_until("the key", || out.look().len() >= 2 * taps);
            let arrived: &Seen = &out.look()[2 * taps - 2];
            late.push(arrived.0.duration_since(written).unwrap_or_default());
            pause(5);
        }
        let took = start.elapsed();
        assert!(!client.wait().unwrap().success(), "{name} is no profile");
        assert!(apart, "{name} ran in the process that holds the keyboard");
        let typed = out.typed();
        assert_eq!(typed, vec!["+B -B"; taps].join(" "), "{name}");
        late.sort_unstable();
        let [half, worst] = [late[taps / 2], late[taps - 1]];
        println!("{name}: refused after {took:?}; {taps} taps, late by {half:?} (half), {worst:?} (worst)");
        assert!(half < Duration::from_millis(2), "{name}: {half:?}");
        // The process that ran it is gone, so the next profile can be read.
        wait_until("its process to end", || children(worker.as_raw()) == 0);
        let status = service.ok(&["status"]);
        assert_eq!(status["profile"], "first");
        assert_eq!(status["mode"], "remapping");
        assert_eq!(status["crashes_in_a_row"], 0);
        assert_eq!(service.worker(), worker, "it is still the same process");
    }
    let grown = memory(worker.as_raw()) - before;
    println!("the service itself needed {grown} kB more");
    assert!(grown < 4_096, "{grown} kB");
    service.profile("next", &rules("A = \"C\""));
    service.use_and_keep("next");
    k.tap("A");
    out.expect("+C -C");
}
