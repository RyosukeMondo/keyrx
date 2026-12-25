//! What Rhai leaves out or works out before it runs a script: statements
//! without an effect, constant expressions, and what stands around them. An
//! unknown name there is no mistake, and elsewhere it is one.

use crate::generator::Generator;

/// Without an effect; `NAME` is a name that nothing has.
const USELESS: &[&str] = &[
    "NAME;",
    "CapsLock;",
    "MD_00;",
    "[NAME, 1];",
    "[NAME, 1][1];",
    "#{ a: NAME };",
    "#{ a: NAME }.a;",
    "NAME && true;",
    "true || NAME;",
    "false && NAME;",
    "NAME ?? 1;",
    "() ?? 1;",
    "`${NAME}`;",
    "\"a\";",
    "1 + 2 * 3;",
    "\"a\" + 1;",
    "();",
    "{}",
    "{ NAME; }",
    "{ NAME; 1 }",
    "if NAME {}",
    "if NAME {} else {}",
    "if NAME { 1; } else { 2; }",
    "if false { NAME(); }",
    "if true { NAME; }",
    "if 1 == 2 { NAME(); }",
    "if \"a\" == \"a\" { } else { NAME(); }",
    "while false { NAME(); }",
    "do { NAME; } while false;",
    "loop { NAME; break; }",
    "for n in 0..2 { NAME; }",
    "for n in 0..2 { n; }",
    "for n in NAME {}",
    "switch 1 { 1 => 2, _ => NAME() }",
    "switch 1 { 1 if false => NAME(), _ => 2 }",
    "switch NAME { _ => 1 }",
    "switch 5 { 0..3 => NAME(), 3..=5 => (), _ => NAME() }",
    "let unused = 1;",
    "const UNUSED = 1 + 1; UNUSED;",
    "Fn(\"NAME\");",
    "type_of(1);",
    "try { NAME; } catch {}",
    "try { NAME(); } catch {}",
    "try { NAME; } catch (e) { e; }",
    "let x = 1; x = x + 1; x;",
    "let x = [3, 1, 2]; x.sort(|a, b| a < b);",
    "let x = \"abab\"; x.replace(\"a\", \"cc\"); x.len();",
    "print(#{ a: [1, 'b'], b: () }.to_json());",
];

/// The same at first sight, but a script ends there.
const WRONG: &[&str] = &[
    "NAME.len;",
    "NAME[0];",
    "NAME == 1;",
    "NAME + \"a\";",
    "-NAME;",
    "!NAME;",
    "1 / 0;",
    "while NAME { break; }",
    "let unused = NAME;",
    "const UNUSED = NAME;",
    "let f = || { NAME; };",
    "let f = || NAME; f;",
    "let f = |a| { a; NAME; 1 }; f.call(2);",
    "type_of(NAME);",
    "fn_that_is_not();",
];

/// Conditions, most of them known before the script runs.
const CONDITIONS: &[&str] = &[
    "true",
    "false",
    "1 + 1 == 2",
    "\"a\" + \"b\" == \"ab\"",
    "\"a\" < \"b\" && 3 > 2",
    "0.1 + 0.2 == 0.3",
    "LAYER == \"MD_00\"",
    "LAYER != \"MD_00\" || base > 50",
    "!false",
    "type_of(1) == \"i64\"",
    "[1, 2, 3][1] == 2",
    "#{ a: 1 }.a == 1",
    "(5 % 3) ** 2 == 4",
    "[\"b\", \"a\"].len() == 2",
    "() == ()",
    "1 in [1, 2]",
];

impl Generator<'_> {
    /// A name that is new, mostly.
    fn named(&mut self, text: &str) -> String {
        let name = match self.r.below(40) {
            0 => "LAYER".to_owned(),
            1 => "base".to_owned(),
            n => format!("nosuch{n}"),
        };
        text.replace("NAME", &name)
    }

    /// One or two odd statements.
    pub fn odd(&mut self) -> String {
        let mut out = String::new();
        for _ in 0..=self.r.below(2) {
            // A mistake that nothing catches hides everything else.
            let wrong = self.r.chance(30);
            let text = self.one(if wrong { WRONG } else { USELESS });
            let text = self.named(text);
            if wrong && self.r.chance(97) {
                out.push_str(&format!("try {{\n{text}\n}} catch {{ }}\n"));
            } else {
                out.push_str(&format!("{text}\n"));
            }
        }
        out
    }

    /// `rules` where Rhai may see before whether they are ever reached.
    pub fn under_conditions(&mut self, rules: &[String]) -> String {
        let mut out = String::new();
        for rule in rules {
            let test = self.one(CONDITIONS);
            let kind = self.r.below(10);
            let wrong = matches!(kind, 2 | 3) && self.r.chance(50);
            let odd = self.one(if wrong { WRONG } else { USELESS });
            let odd = self.named(odd);
            let first = self.r.below(2);
            out.push_str(&match kind {
                0 => format!("if {test} {{\n{rule};\n}}\n"),
                1 => format!("if {test} {{ }} else {{\n{rule};\n}}\n"),
                2 => format!("try {{ {odd} }} catch {{\n{rule};\n}}\n"),
                3 => format!("try {{\n{odd}\n{rule};\n}} catch {{ }}\n"),
                4 => format!("while {test} {{\n{rule};\nbreak;\n}}\n"),
                5 => format!("switch {test} {{\ntrue => {{\n{rule};\n}}\n_ => {{ {odd} }}\n}}\n"),
                6 => format!("{{\n{odd}\n{rule};\n}}\n"),
                7 => format!("let run = || {{\n{odd}\n{rule};\n}};\nrun.call();\n"),
                // Rhai forgets `a` and takes `turn`, see `dropped.rs`.
                8 => format!(
                    "for turn in {first}..5 {{\nlet go = {{ let a = 1; switch a {{ 1 => true, _ => \
                     false }} }};\nif go {{\n{rule};\n}}\nbreak;\n}}\n"
                ),
                _ => format!("if {test} {{ {odd} }}\n{rule};\n"),
            });
        }
        out
    }
}
