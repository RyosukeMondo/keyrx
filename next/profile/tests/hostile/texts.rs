//! The scripts.

/// Name, script, and a part of the message it must end with; empty: it is
/// Each is two times the one before.
fn constants(before: &str, after: &str) -> String {
    let twice = |n| format!("const a{n} = {before}a{0}, a{0}{after};\n", n - 1);
    let all: String = (1..40).map(twice).collect();
    format!("const a0 = [\"x\"];\n{all}")
}

/// allowed to succeed.
pub const SCRIPTS: &[(&str, &str, &str)] = &[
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
    (
        "replace multiplies",
        "let s = \"a\"; for i in 0..15 { s += s; } s += s.sub_string(0, 32767); s.replace(\"a\", s);",
        "a text grows",
    ),
    (
        "replace multiplies in try",
        "let s = \"a\"; for i in 0..14 { s += s; }\n\
         loop { try { let u = s; u.replace(\"a\", s); } catch {} }",
        "a text grows",
    ),
    (
        "replace of nothing and of a letter",
        "let s = \"\"; s.pad(60000, 'a'); let t = s; try { t.replace('a', s); } catch {} \
         s.replace(\"\", s);",
        "a text grows",
    ),
    (
        "closures share closures, as texts",
        "let x = #{a: 1};\nfor i in 0..60 { let p = x; let f = || p; x = #{a: f, b: f}; }\n\
         let t = \"\" + x; let u = x.to_string(); let v = `${x}`; print(x); debug(x);\n\
         let s = x.to_json();",
        "a text grows",
    ),
    (
        "closures share closures, compared",
        "let x = [1]; let y = [1]; for i in 0..60 { let p = x; let f = || p; x = [f, f];\n\
         let q = y; let g = || q; y = [g, g]; }\nx.contains(x); x.index_of(x[0]); x.dedup(); \
         let s = x == y;",
        "does not work with",
    ),
    ("a huge blob", "let b = blob(100000000000);", "a list grows"),
    (
        "pads lists with lists",
        "let a = []; a.pad(5000, 1); let b = []; b.pad(9999, a);",
        "pad() would copy a large value",
    ),
    (
        "pads with a function that keeps a list",
        "let l = []; l.pad(9999, 1); let f = Fn(\"abs\").curry(l); let a = []; a.pad(9999, f);",
        "pad() would copy a large value",
    ),
    (
        "pads with a map of such functions",
        "let l = []; l.pad(9999, 1); let f = #{ a: Fn(\"abs\").curry(l) }; let a = []; \
         a.pad(3000, f);",
        "pad() would copy a large value",
    ),
    (
        "writes such a function many times",
        "$keeping",
        "",
    ),
    (
        "copies a list for every entry",
        "let l = []; l.pad(9999, 1); let e = []; e.pad(9999, 0); \
         let a = e.map(Fn(\"extract\").curry(l));",
        "MB of memory",
    ),
    (
        "sort that contradicts itself",
        "let c = #{n: 0}; let b = []; for i in 0..5000 { b.push(i); }\n\
         b.sort(|x, y| { c.n = (c.n * 7 + 3) % 11; if c.n > 5 { 1 } else { -1 } });",
        "",
    ),
    ("constants double", "$constants", "constants of this file"),
    (
        "constants double in blocks",
        "$constants_in_blocks",
        "constants of this file",
    ),
    (
        "constants double in if",
        "$constants_in_if",
        "constants of this file",
    ),
    (
        "constants double in switch",
        "$constants_in_switch",
        "constants of this file",
    ),
    ("constant texts add up", "$constant_texts", "constants of this file"),
    ("blocks side by side", "$empty_blocks", "too many statements and blocks"),
    ("blocks in blocks", "$deep_blocks", "too many statements and blocks"),
    ("blocks of nothing", "$nothing_blocks", "too many statements and blocks"),
    ("empty maps", "$empty_maps", ""),
    ("empty statements", "$empty_statements", ""),
    ("most blocks", "$most_blocks", ""),
    ("many cases", "$cases", ""),
    ("large files without end", "loop { load(\"names.rhai\"); }", "steps"),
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

pub fn text(script: &str) -> String {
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
        "$constants" => constants("[", "]"),
        "$constants_in_blocks" => constants("{ 1; [", "] }"),
        "$constants_in_if" => constants("(if true { 1; [", "] } else { 0 })"),
        "$constants_in_switch" => constants("switch 7 { 1 => 2, _ => { const b = 1; [", "] } }"),
        "$keeping" => {
            let many = "f,".repeat(9_999);
            format!(
                "let l = []; l.pad(9999, 1); let f = Fn(\"abs\").curry(l); let a = [{many}];"
            )
        }
        "$constant_texts" => {
            let long = "x".repeat(32_000);
            let twice = "const b = a + a;".repeat(10_000);
            format!("const a = \"{long}\";{twice}")
        }
        "$empty_blocks" => "{a}".repeat(80_000),
        "$deep_blocks" => format!("{}{}", "{a;".repeat(30), "}".repeat(30)).repeat(2_000),
        "$nothing_blocks" => "{;}".repeat(80_000),
        "$empty_maps" => "#{};".repeat(60_000),
        "$empty_statements" => ";".repeat(1024 * 256 - 10),
        "$most_blocks" => "{a}".repeat(13_500),
        "$cases" => {
            let cases: String = (0..14_000).map(|n| format!("{n} => f(),\n")).collect();
            format!("fn f() {{ 1 }} let x = 1; switch x {{ {cases} }}")
        }
        "$names" => format!("let a = 1;{}", "a;".repeat(1024 * 128 - 10)),
        other => other.to_owned(),
    }
}

/// Functions calling each other as deep as they may, each inside as many
/// brackets as there may be, with `last` at the bottom.
pub fn both(last: &str) -> String {
    let (open, close) = ("[".repeat(28), "]".repeat(28));
    format!("fn f(n) {{ if n == 0 {{ {last} f(0) }} else {{ {open}f(n - 1){close} }} }} f(98);")
}
