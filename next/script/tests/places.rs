//! Every rule, note and problem names the file it is written in, also when a
//! function goes from one file to another.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use std::path::{Path, MAIN_SEPARATOR};
use std::sync::Arc;

use common::{inside, with};
use keyrx_engine::{Key, RuleId};
use keyrx_script::{run, Host, Imported, Importer, Limits, Script};

/// Key and place of each rule.
fn places(script: &Script) -> Vec<String> {
    let rules = script.keymap.blocks[0].rules();
    let ids = (0..).map(RuleId).zip(rules);
    ids.map(|(id, rule)| {
        let place = script.places.of(0, id).unwrap();
        format!("{} {place}", rule.key.name().unwrap())
    })
    .collect()
}

#[test]
fn a_function_handed_to_another_file_stands_in_its_own() {
    let main = "import \"helpers\" as h;\ndevice_start(\"*\");\nh::each([\"CapsLock\"], |k| {\n  \
                let to = \"VK_Escape\";\n  map(k, to);\n});\ndevice_end();";
    let helpers = "fn each(keys, f) {\n\n\n  for k in keys { f.call(k); }\n}";
    let script = with(main, &[("helpers.rhai", helpers)]).unwrap();
    assert_eq!(places(&script), ["CapsLock main.rhai:5"]);
}

#[test]
fn every_way_to_call_from_another_file() {
    let main = "import \"m\" as m;\ndevice_start(\"*\");\nm::ok(\"A\");\nm::cb(|k|\n   map(k, \
                \"VK_B\"));\nlet g = m::mk();\ng.call(\"D\");\nm::viaptr(\"E\");\nFn(\"map\")\
                .call(\"F\",\n  \"VK_V\");\nm::dbl();\n[\"H\"].for_each(|| map(this, \
                \"VK_U\"));\nm::here(Fn(\"own\"));\nfn own(k) {\nmap(k, \"VK_T\"); }\ndevice_end();";
    let m = "fn ok(k) {\n\n  map(k, \"VK_Z\");\n}\nfn cb(f) {\n  f.call(\"C\");\n}\nfn mk() {\n   \
             return |k| map(k, \"VK_Y\");\n}\nfn viaptr(k) { Fn(\"map\").call(k, \"VK_X\"); }\nfn \
             dbl() { load(\"inner.rhai\"); }\nfn here(f) { f.call(\"J\"); }";
    let files = [("m.rhai", m), ("inner.rhai", "\nmap(\"I\", \"VK_W\");")];
    let script = with(main, &files).unwrap();
    let wanted = [
        "A m.rhai:3",
        "C main.rhai:5",
        "D m.rhai:9",
        "E m.rhai:11",
        "F main.rhai:9",
        "I inner.rhai:2",
        "H main.rhai:12",
        "J main.rhai:15",
    ];
    assert_eq!(places(&script), wanted);
}

#[test]
fn a_mistake_in_a_function_from_another_file() {
    let m = [(
        "m.rhai",
        "fn mk() {\n\n  return |k| map(k, \"VK_Y\");\n}\nfn cb(f) { f.call(\"C\"); }",
    )];
    let problem = |main: &str| with(main, &m).unwrap_err().to_string();
    let text = "import \"m\" as m;\ndevice_start(\"*\");\nlet g = m::mk();\ng.call(\"Nope\");";
    let said = "there is no key \"Nope\"; did you mean \"Home\"?";
    assert_eq!(problem(text), format!("m.rhai:3: {said}"));
    let text = "import \"m\" as m;\ndevice_start(\"*\");\nm::cb(|k| \n\n  map(\"Nope\", k));";
    assert_eq!(problem(text), format!("main.rhai:5: {said}"));
}

/// Files in folders, looked up beside the one that asks.
struct Folders(&'static [(&'static str, &'static str)]);

impl Importer for Folders {
    fn import(&self, from: &str, path: &str, _: usize) -> Result<Imported, String> {
        let name = Path::new(from).with_file_name(path);
        let name = name.display().to_string().replace(MAIN_SEPARATOR, "/");
        let file = self.0.iter().find(|(known, _)| *known == name);
        let (_, text) = file.ok_or_else(|| format!("no {name}"))?;
        let text = (*text).to_owned();
        Ok(Imported { name, text })
    }
}

#[test]
fn load_looks_beside_the_file_it_is_written_in() {
    let files = Folders(&[
        ("x.rhai", "map(\"A\", \"VK_1\");"),
        ("sub/x.rhai", "map(\"A\", \"VK_2\");"),
        (
            "sub/h.rhai",
            "fn go2(f) { f.call(); }\nfn own() { || load(\"x.rhai\") }",
        ),
        ("sub/y.rhai", "fn y() { 1 }"),
    ]);
    let host = Host::only(Arc::new(files));
    let first = |call: &str| {
        let text = format!(
            "import \"sub/h\" as h; device_start(\"*\");\n{call}\ndevice_end(); fn y() {{ \
             import \"sub/y\" as y; }}"
        );
        let script = run("main.rhai", &text, &host, &Limits::default()).unwrap();
        let rule = script.keymap.blocks[0].rules()[0].clone();
        (rule.action, places(&script))
    };
    let types = |name| keyrx_engine::Action::Keys(vec![Key::from_name(name).unwrap()]);
    let here = first("h::go2(|| load(\"x.rhai\"));");
    assert_eq!(here, (types("Num1"), vec!["A x.rhai:1".to_owned()]));
    let there = first("let f = h::own(); f.call();");
    assert_eq!(there, (types("Num2"), vec!["A sub/x.rhai:1".to_owned()]));
    let handed = first("[\"x.rhai\"].for_each(|| load(this));");
    assert_eq!(handed.1, ["A x.rhai:1"]);
}

#[test]
fn a_calculation_that_fails_has_a_line() {
    let at = |text: &str| {
        let problem = inside(text).unwrap_err();
        assert_eq!(problem.place.file, "main.rhai");
        (problem.place.line, problem.message)
    };
    for text in [
        "\nlet x = 10;\nlet y = x / 0;",
        "\nlet x = 99999999999;\nlet y = x ** x;",
        "\nlet x = 9223372036854775807;\nif x + 1 > 0 {}",
        "\nlet x = 1;\nlet y = [x % (x - 1)];",
        "\nfn f(x) { let y = 1;\ny / x }\nf(0);",
    ] {
        assert_eq!(at(text).0, 3, "{text}");
    }
    let (line, message) = at("let s = \"0123456789\";\n\nfor i in 0..20 {\n s = s + s; }");
    assert_eq!(line, 4);
    assert!(message.starts_with("a text grows over"), "{message}");
}

#[test]
fn printing_knows_its_line() {
    let text = "\nprint();\nprint(true);\nprint('c');\nprint(1.5);\nprint(());\nprint(#{a: \
                1});\nprint([1, \"b\"]);\nprint(0..3);\nprint(Fn(\"x\"));\nprint(blob(2, 7));\n\
                debug(\"d\");\n";
    let script = inside(text).unwrap();
    let notes: Vec<_> = script.notes.iter().map(ToString::to_string).collect();
    let wanted = [
        "main.rhai:2: ",
        "main.rhai:3: true",
        "main.rhai:4: c",
        "main.rhai:5: 1.5",
        "main.rhai:6: ",
        "main.rhai:7: #{\"a\": 1}",
        "main.rhai:8: [1, \"b\"]",
        "main.rhai:9: 0..3",
        "main.rhai:10: Fn(x)",
        "main.rhai:11: [0707]",
        "main.rhai:12: \"d\"",
    ];
    assert_eq!(notes, wanted);
}

#[test]
fn a_loop_that_gives_a_key_two_rules_says_so() {
    let problem = inside("\nfor n in 0..2 {\nmap(\"A\", \"VK_B\");\n}").unwrap_err();
    let wanted = "main.rhai:3: A already has a rule in this block, made by this same line \
                  before; a loop or function gives it the same key again";
    assert_eq!(problem.to_string(), wanted);
}

#[test]
fn files_with_too_many_lines_are_refused_and_not_mixed_up() {
    let long: &'static str = Box::leak("\n".repeat(70_000).into_boxed_str());
    let text = "device_start(\"*\");\nimport \"long\" as l;\ndevice_end();";
    let problem = with(text, &[("long.rhai", long)]).unwrap_err();
    assert!(
        problem.message.contains("65535 lines together"),
        "{problem}"
    );
    let main = format!(
        "device_start(\"*\");\nmap(\"A\", \"VK_B\");{long}map(\"B\", \"VK_C\"); device_end();"
    );
    let script = with(&main, &[]).unwrap();
    assert_eq!(places(&script), ["A main.rhai:2", "B main.rhai"]);
}
