//! Scripts that never end, eat memory or dig deep. Each runs in a process of
//! its own under `ulimit -v`; `--nocapture` shows what it needed.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::useless_format)]
#![cfg(target_os = "linux")]

mod texts;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use texts::{both, text, SCRIPTS};

/// KB of address space for the child; 256 MB of it are the stack.
const MOST_KB: u64 = 1024 * 1024;
/// MB of memory really used, with the test program itself.
const MOST_MB: u64 = 150;
const WHICH: &str = "KEYRX_HOSTILE";

/// The child: runs one script and tells what it needed.
#[test]
fn child() {
    let Some(which) = std::env::var_os(WHICH) else {
        return;
    };
    let start = Instant::now();
    let result = keyrx_profile::load(&PathBuf::from(which));
    let took = start.elapsed();
    let message = match result {
        Ok(_) => "accepted".to_owned(),
        Err(problems) => problems[0].message.clone(),
    };
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let value = |name: &str| {
        let line = status.lines().find(|l| l.starts_with(name)).unwrap();
        line.split_whitespace().nth(1).unwrap().to_owned()
    };
    let (peak, space) = (value("VmHWM"), value("VmPeak"));
    println!("\nRESULT\t{}\t{peak}\t{space}\t{message}", took.as_millis());
}

/// A folder with the files that some scripts load.
fn folder(at: usize) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("hostile/{at}"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("stdlib")).unwrap();
    let file = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
    file("ring.rhai", "load(\"ring2.rhai\");");
    file("ring2.rhai", "load(\"ring.rhai\");");
    file("deep.rhai", "fn f(n) { f(n + 1) } f(0);");
    file("empty.rhai", "");
    for n in 1..=4 {
        let next = format!("import \"both{}\" as m;", n + 1);
        file(
            &format!("both{n}.rhai"),
            &both(if n < 4 { &next } else { "" }),
        );
    }
    file(
        "names.rhai",
        &format!("let a = 1;{}", "a;".repeat(1024 * 100)),
    );
    file("huge.rhai", &"a;".repeat(1024 * 1024));
    std::os::unix::fs::symlink("/etc/passwd", folder.join("link.rhai")).unwrap();
    std::os::unix::fs::symlink("/dev/zero", folder.join("zero.rhai")).unwrap();
    folder
}

/// Runs one script in a child; a line of the table and whether it is as wanted.
fn measure(at: usize) -> (String, bool) {
    let (name, script, wanted) = SCRIPTS[at];
    let folder = folder(at);
    let main = folder.join("main.rhai");
    std::fs::write(&main, text(script)).unwrap();
    let run = Command::new("sh")
        .args(["-c", "ulimit -v \"$1\"; shift; exec \"$@\"", "sh"])
        .arg(MOST_KB.to_string())
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", "child", "--nocapture"])
        .env(WHICH, &main)
        .output()
        .unwrap();
    std::fs::remove_dir_all(folder).unwrap();
    let out = String::from_utf8_lossy(&run.stdout);
    let Some(line) = out.lines().find(|l| l.starts_with("RESULT")) else {
        let error = String::from_utf8_lossy(&run.stderr);
        let line = format!("{name:<34} CRASH {:?} {}", run.status, error.trim());
        return (line, false);
    };
    let parts: Vec<_> = line.split('\t').collect();
    let mb = |at: usize| parts[at].parse::<u64>().unwrap() / 1024;
    let (ms, peak, space) = (parts[1], mb(2), mb(3));
    let message: String = parts[4].chars().take(60).collect();
    // A slow computer gets to the last resort first.
    let said = parts[4].contains(wanted) || parts[4].contains("runs longer");
    let line = format!("{name:<34} {ms:>7} {peak:>8} {space:>8}  {message}");
    (line, said && peak < MOST_MB)
}

#[test]
fn hostile_scripts_end_within_the_limits() {
    if std::env::var_os(WHICH).is_some() {
        return;
    }
    let only = std::env::var("KEYRX_ONLY").unwrap_or_default();
    let next = AtomicUsize::new(0);
    let results: Vec<_> = std::thread::scope(|scope| {
        let work = || {
            let mut done = Vec::new();
            loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                let Some((name, ..)) = SCRIPTS.get(at) else {
                    return done;
                };
                if name.contains(&only) {
                    done.push((at, measure(at)));
                }
            }
        };
        let threads: Vec<_> = (0..4).map(|_| scope.spawn(work)).collect();
        let done = threads.into_iter().flat_map(|t| t.join().unwrap());
        done.collect::<BTreeMap<_, _>>().into_values().collect()
    });
    println!(
        "{:<34} {:>7} {:>8} {:>8}",
        "script", "ms", "peak MB", "space MB"
    );
    results.iter().for_each(|(line, _)| println!("{line}"));
    let wrong: Vec<_> = results.iter().filter(|(_, right)| !right).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
