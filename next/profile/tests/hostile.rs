//! Scripts that never end, eat memory or dig deep. Each runs in a process of
//! its own under `ulimit -v`; `--nocapture` shows what it needed.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::useless_format)]
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// KB of address space for the child; 256 MB of it are the stack.
const MOST_KB: u64 = 1024 * 1024;
/// MB of memory really used, with the test program itself.
const MOST_MB: u64 = 150;
const WHICH: &str = "KEYRX_HOSTILE";

/// Name, script, and a part of the message it must end with; empty: it is
/// allowed to succeed.
const SCRIPTS: &[(&str, &str, &str)] = &[
    ("endless loop", "loop {}", "steps"),
    (
        "endless loop in try",
        "loop { try { loop {} } catch {} }",
        "steps",
    ),
    (
        "text doubles",
        "let s = \"x\"; loop { s += s; }",
        "a text grows",
    ),
    (
        "list doubles",
        "let a = [1]; loop { a += a; }",
        "a list grows",
    ),
    (
        "list in list doubles",
        "let a = [1]; loop { a = [a, a]; }",
        "a list grows",
    ),
    (
        "list in itself",
        "let a = []; loop { a = [a]; }",
        "a list grows",
    ),
    (
        "map in itself",
        "let a = #{}; loop { a = #{ x: a }; }",
        "an object map grows",
    ),
    (
        "map grows",
        "let a = #{}; let n = 0; loop { a[\"k\" + n] = n; n += 1; }",
        "steps",
    ),
    (
        "list of long texts",
        "let s = \"\"; s.pad(60000, \"x\"); let a = []; loop { a.push(s); }",
        "a text grows",
    ),
    (
        "many full variables",
        "fn f(n, a) { let b = a; let c = a; let d = a; let e = a; f(n + 1, a); }\n\
         let a = []; a.pad(9999, \"text\"); f(0, a);",
        "",
    ),
    (
        "calls with calls",
        "fn f(n, a) { let b = a; if n > 0 { f(n - 1, a); f(n - 1, a); } }\n\
         let a = []; a.pad(9999, 1); f(90, a);",
        "",
    ),
    (
        "closures keep lists",
        "fn f(a) { let b = a; b[0] = 1; || b }\nlet all = [];\n\
         let a = []; a.pad(9999, 1); loop { all.push(f(a)); }",
        "memory",
    ),
    (
        "curry doubles",
        "let f = |x, y| 1; let a = [1, 2, 3]; loop { f = f.curry(f); }",
        "",
    ),
    (
        "curry of lists doubles",
        "let a = []; a.pad(1000, 1); loop { let f = Fn(\"x\"); a = [f.curry(a), f.curry(a)]; }",
        "memory",
    ),
    (
        "chain of closures",
        "let f = || 1; loop { let g = f; f = || g.call(); }",
        "",
    ),
    (
        "chain of closures, compared",
        "let f = || 1; for n in 0..20000 { let g = f; f = || g.call(); }\n\
         print([f].to_debug()); switch f { 1 => 2, _ => 3 } print([f] == [f]);",
        "does not work with",
    ),
    (
        "closures share closures, printed",
        "let f = || 1; for n in 0..60 { let g = f; let h = f; f = || g.call() + h.call(); }\n\
         print([f].to_debug()); switch f { 1 => 2, _ => 3 } print([f] == [f]);",
        "",
    ),
    (
        "curry shares, printed",
        "let f = Fn(\"abs\"); for n in 0..16 { f = f.curry(f).curry(f); }\n\
         print([f].to_debug()); switch f { 1 => 2, _ => 3 }",
        "",
    ),
    (
        "deep chain of lists",
        "let a = [1]; loop { for n in 0..500 { a = [take(a)]; } a = [Fn(\"x\").curry(take(a))]; }",
        "",
    ),
    (
        "deep chain of maps",
        "let a = #{}; loop { for n in 0..500 { a = #{ x: take(a) }; } \
         a = #{ x: Fn(\"x\").curry(take(a)) }; }",
        "memory",
    ),
    (
        "closure keeps itself",
        "let a = [1]; loop { let f = || a; a = [f]; }",
        "",
    ),
    ("deep calls", "fn f(n) { 1 + f(n + 1) } f(0);", "deep"),
    ("deep calls in deep brackets", "$both", "deep"),
    (
        "the same through four imports",
        // Without optimization the stack for it is over the limit of memory.
        "import \"both1\" as m;",
        "",
    ),
    (
        "deep calls by closures",
        "let f = |g, n| g.call(g, n + 1); f.call(f, 0);",
        "deep",
    ),
    (
        "sorts long lists",
        "let a = []; a.pad(9999, 1); loop { a.sort(); a.reverse(); }",
        "",
    ),
    (
        "sorts long texts",
        "let a = []; for n in 0..9999 { a.push(\"abcdef\" + n); } loop { a.sort(); a.dedup(); }",
        "",
    ),
    (
        "searches long texts",
        "let s = \"\"; s.pad(60000, \"a\"); loop { s.index_of(\"aaaaab\"); }",
        "",
    ),
    (
        "splits long texts",
        "let s = \"\"; s.pad(9000, \"a\"); let k = []; loop { k = s.split(); }",
        "",
    ),
    ("many rules", "$rules", "rules and blocks"),
    ("many rules for one key", "$one_key", ""),
    ("many blocks", "$blocks", "device_start blocks"),
    ("many conditions", "$conditions", "up to 16 conditions"),
    ("many functions", "$functions", "functions"),
    ("deep brackets", "$brackets", "inside each other"),
    ("deep blocks", "$braces", "inside each other"),
    ("large file", "$large", "larger than"),
    ("largest file of names", "$names", ""),
    ("many variables in a file", "$names_2", ""),
    ("prints without end", "loop { print(\"hello\"); }", "steps"),
    (
        "throws a chain",
        "let f = || 1; for n in 0..9999 { let g = f; f = || g.call(); } throw f;",
        "throw",
    ),
    ("loads itself", "load(\"main.rhai\");", "loads itself"),
    ("imports itself", "import \"main\" as m;", "loads itself"),
    ("loads in a ring", "load(\"ring.rhai\");", "loads itself"),
    (
        "loads by calls",
        "fn f(n) { if n == 0 { load(\"deep.rhai\"); } else { f(n - 1); } } f(90);",
        "deep",
    ),
    (
        "loads without end",
        "loop { try { load(\"empty.rhai\"); } catch {} }",
        "steps",
    ),
    ("loads a huge file", "load(\"huge.rhai\");", "larger than"),
    (
        "path out of the folder",
        "load(\"../../../../etc/passwd\");",
        "without \"..\"",
    ),
    (
        "absolute path",
        "load(\"/etc/passwd\");",
        "not starting with",
    ),
    (
        "import out of the folder",
        "import \"../../etc/passwd\" as x;",
        "without \"..\"",
    ),
    (
        "link to a secret",
        "load(\"link.rhai\");",
        "not a .rhai file",
    ),
    ("a folder", "load(\"stdlib\");", "not a file"),
    ("a device", "load(\"zero.rhai\");", "not a .rhai file"),
    ("reads the time", "timestamp();", "cannot use the time"),
    ("sleeps", "sleep(1000000);", "cannot use the time"),
    ("evaluates", "eval(\"loop {}\");", "eval() is not available"),
];

fn text(script: &str) -> String {
    let head = "device_start(\"*\");\n";
    let layers = "let all = []; for n in 0..200 { all.push(n); }\n";
    match script {
        "$rules" => format!(
            "for d in 0..400 {{ device_start(\"k\" + d);\nfor n in 0..=9 {{ for i in [\"\", \"pad\"] \
             {{ map(\"Num\" + i + n, \"VK_A\"); }} }}\nfor l in [\"00\", \"01\", \"02\"] {{ \
             when_start(\"MD_\" + l); map(\"A\", \"VK_B\"); when_end(); }}\ndevice_end(); }}"
        ),
        "$one_key" => format!(
            "{head}for a in 0..70 {{ for b in 0..70 {{ when_start([`MD_${{a.to_hex()}}`, \
             `LK_${{b.to_hex()}}`]); map(\"A\", \"VK_B\"); when_end(); }} }}\ndevice_end();"
        ),
        "$blocks" => "for n in 0..100000 { device_start(\"k\" + n); device_end(); }".into(),
        "$conditions" => format!(
            "{head}{layers}when_start(all.map(|n| `MD_${{n.to_hex()}}`)); when_end(); device_end();"
        ),
        "$names_2" => ["let abc;".repeat(16_000), "b;".repeat(60_000)].concat(),
        "$functions" => (0..15_000).map(|n| format!("fn f{n}(){{}}\n")).collect(),
        "$brackets" => format!("let a = {}1{};", "(".repeat(100_000), ")".repeat(100_000)),
        "$both" => both(""),
        "$braces" => "{".repeat(200_000),
        "$large" => "a;".repeat(1024 * 1024),
        "$names" => format!("let a = 1;{}", "a;".repeat(1024 * 128 - 10)),
        other => other.to_owned(),
    }
}

/// Functions calling each other as deep as they may, each inside as many
/// brackets as there may be, with `last` at the bottom.
fn both(last: &str) -> String {
    let (open, close) = ("[".repeat(28), "]".repeat(28));
    format!("fn f(n) {{ if n == 0 {{ {last} f(0) }} else {{ {open}f(n - 1){close} }} }} f(98);")
}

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
