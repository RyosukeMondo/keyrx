//! What scripts could always do, although it looks wrong.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use common::{inside, with};

/// The keys that have a rule.
fn keys(text: &str) -> Vec<&'static str> {
    let script = inside(text).unwrap_or_else(|e| panic!("{e}: {text}"));
    let rules = script.keymap.blocks[0].rules().iter();
    rules.map(|r| r.key.name().unwrap()).collect()
}

#[test]
fn what_has_no_effect_is_no_mistake() {
    for useless in [
        "nosuch;",
        "CapsLock;",
        "MD_00;",
        "if nosuch {}",
        "if nosuch { }  else { }",
        "[nosuch];",
        "#{ a: nosuch };",
        "{ nosuch; }",
        "if false { nosuch(); }",
        "while false { nosuch(); }",
        "[1, 2][0];",
        "1; \"a\"; ();",
        "nosuch && true;",
        "try { nosuch; } catch { map(\"Q\", \"VK_W\"); }",
        "try { 1 + 1; } catch { map(\"Q\", \"VK_W\"); }",
    ] {
        assert_eq!(
            keys(&format!("{useless} map(\"A\", \"VK_B\");")),
            ["A"],
            "{useless}"
        );
    }
    assert_eq!(
        keys("try { nosuch(); } catch { map(\"Q\", \"VK_W\"); }"),
        ["Q"]
    );
    assert_eq!(
        keys("fn f() { nosuch; 1 } f(); map(\"A\", \"VK_B\");"),
        ["A"]
    );
}

#[test]
fn a_file_may_hold_any_number_of_empty_statements() {
    let text = format!("{}map(\"A\", \"VK_B\");", ";".repeat(200_000));
    assert_eq!(keys(&text), ["A"]);
}

#[test]
fn constant_expressions_cost_no_steps() {
    let ones = vec!["1"; 30].join(" + ");
    let text = format!("let n = 0; for i in 0..60000 {{ n = ({ones}); }}\nmap(\"A\", \"VK_B\");");
    assert_eq!(keys(&text), ["A"]);
}

#[test]
fn the_kind_of_a_combination_has_its_old_name() {
    let text =
        "let m = with_shift(\"VK_A\"); if type_of(m).contains(\"ModifiedKey\") { map(\"A\", m); }";
    assert_eq!(keys(text), ["A"]);
}

#[test]
fn names_may_be_long() {
    let long = "x".repeat(60_000);
    let text = format!(
        "device_start(\"{long}*\"); when_device_start(\"{long}\"); map(\"A\", \"VK_B\"); \
         when_device_end(); device_end();"
    );
    let script = with(&text, &[]).unwrap();
    assert_eq!(script.keymap.blocks[0].rules().len(), 1);
    let many = format!(
        "let n = \"{long}\"; when_device_start(n); for k in [\"A\", \"B\", \"C\"] {{ map(k, \
         \"VK_D\"); }} when_device_end();"
    );
    assert_eq!(keys(&many).len(), 3);
    let every = format!(
        "let n = \"{long}\"; for i in 0..9 {{ when_device_start(n + i); for j in 1..=24 {{ \
         map(\"F\" + j, \"VK_D\"); }} when_device_end(); }}"
    );
    let problem = inside(&every).unwrap_err();
    assert!(problem.message.contains("need more than 8 MB"), "{problem}");
    let devices = format!("for i in 0..9 {{ device_start(\"{long}\" + i); device_end(); }}");
    let problem = with(&devices, &[]).unwrap_err();
    assert!(
        problem.message.contains("up to 100 KB together"),
        "{problem}"
    );
}

#[test]
fn sort_gives_the_usual_order_and_never_fails() {
    let sorted = |text: &str| {
        let script = inside(&format!("print({text});")).unwrap();
        script.notes[0].message.clone()
    };
    let by = "let a = [5, 3, 9, 1, 3]; a.sort(|x, y| x - y); a";
    assert_eq!(sorted(&format!("{{{by}}}")), "[1, 3, 3, 5, 9]");
    let by = "let a = [\"bb\", \"a\", \"cc\", \"d\"]; a.sort(|x, y| x.len() < y.len()); a";
    assert_eq!(
        sorted(&format!("{{{by}}}")),
        "[\"a\", \"d\", \"bb\", \"cc\"]"
    );
    let equal = "let a = [\"b1\", \"a1\", \"c1\"]; a.sort(|x, y| x.len() - y.len()); a";
    assert_eq!(sorted(&format!("{{{equal}}}")), "[\"b1\", \"a1\", \"c1\"]");
    let plain = "let a = [\"b\", \"c\", \"a\"]; a.sort(); a";
    assert_eq!(sorted(&format!("{{{plain}}}")), "[\"a\", \"b\", \"c\"]");
    let plain = "let a = [2.5, 0.0 / 0.0, 1.5]; a.sort(); a.len()";
    assert_eq!(sorted(&format!("{{{plain}}}")), "3");
    let random = "let c = #{n: 0}; let b = []; for i in 0..5000 { b.push(i); }\nb.sort(|x, y| { \
                  c.n = (c.n * 7 + 3) % 11; if c.n > 5 { 1 } else { -1 } });";
    assert_eq!(keys(&format!("{random} map(\"A\", \"VK_B\");")), ["A"]);
}

#[test]
fn json_is_written_as_before() {
    let text = "let x = 7; let f = || x; print(#{ a: [1, \"b\\n\", 'c', 1.5, (), true], m: #{}, \
                b: blob(2, 7), f: f, g: Fn(\"g\"), r: 0..3 }.to_json());";
    let script = inside(text).unwrap();
    let json = &script.notes[0].message;
    let (before, after) = json.split_once("[\"anon$").unwrap();
    assert_eq!(
        before,
        "{\"a\":[1,\"b\\n\",'c',1.5,null,true],\"b\":[7,7],\"f\":"
    );
    assert_eq!(
        after.split_once('"').unwrap().1,
        ",7],\"g\":\"g\",\"m\":{},\"r\":0..3}"
    );
}

/// Rhai's mistake stays as it is, because a script may depend on it.
#[test]
fn a_variable_that_rhai_forgets_gives_a_warning() {
    let text =
        "for i in 0..2 {\n  let k = if i == 0 {\n    let a = \"E\";\n    switch a { \"E\" => \
                \"E\", _ => \"T\" }\n  } else { \"R\" };\n  map(k, \"VK_X\");\n}";
    let script = inside(text).unwrap();
    let rules = script.keymap.blocks[0].rules().iter();
    let keys: Vec<_> = rules.map(|r| r.key.name().unwrap()).collect();
    assert_eq!(keys, ["T", "R"]);
    let notes: Vec<_> = script.notes.iter().map(ToString::to_string).collect();
    assert_eq!(notes.len(), 1, "{notes:?}");
    let start = "main.rhai:4: \"a\" does not have its value: Rhai forgets a let";
    assert!(notes[0].starts_with(start), "{notes:?}");
    assert!(notes[0].contains("takes another variable"), "{notes:?}");
}

#[test]
fn a_variable_that_is_not_there_is_an_error_and_no_crash() {
    let text = "let out = {\n  let hand = 1;\n  switch hand { 1 => \"VK_A\", _ => \"VK_B\" }\n};\n\
                map(\"Q\", out);";
    for text in [text.to_owned(), format!("try {{ {text} }} catch {{ }}")] {
        let error = inside(&text).unwrap_err().to_string();
        let start = "main.rhai:3: \"hand\" does not have its value";
        assert!(error.starts_with(start), "{error}");
        assert!(error.contains("stops here"), "{error}");
    }
}

/// What the message above says to do; and nothing is said where all is well.
#[test]
fn a_let_in_front_of_the_block_is_kept() {
    for text in [
        "let a = \"E\"; let k = { switch a { \"E\" => \"E\", _ => \"T\" } }; map(k, \"VK_X\");",
        "fn f(a) { let b = a; switch b { \"E\" => \"E\", _ => \"T\" } } map(f(\"E\"), \"VK_X\");",
        "let a = 1; let f = |x| { let y = x + a; y }; if f.call(1) == 2 { map(\"E\", \"VK_X\"); }",
    ] {
        let script = inside(text).unwrap();
        assert_eq!(keys(text), ["E"], "{text}");
        assert!(script.notes.is_empty(), "{:?}", script.notes);
    }
}

#[test]
fn a_caught_mistake_does_not_name_the_file() {
    let text = "let e = 0; try { #{ a: 1 }.b.c } catch(x) { e = x; } print(e.keys());";
    let script = inside(text).unwrap();
    let keys = &script.notes[0].message;
    assert!(
        keys.contains("\"message\"") && keys.contains("\"line\""),
        "{keys}"
    );
    assert!(!keys.contains("source"), "{keys}");
}

#[test]
fn lists_are_filled_as_before() {
    let filled = |text: &str| {
        let script = inside(&format!("let a = [1]; {text} print(a);")).unwrap();
        script.notes[0].message.clone()
    };
    assert_eq!(filled("a.pad(3, \"x\");"), "[1, \"x\", \"x\"]");
    assert_eq!(
        filled("a.pad(2, [[2], #{ b: 1 }]);"),
        "[1, [[2], #{\"b\": 1}]]"
    );
    assert_eq!(filled("a.pad(1, 2); a.pad(-1, 2); a.pad(0, 2);"), "[1]");
    // Functions that keep little are no problem.
    let text = "let n = 1; let m = 2; let a = []; a.pad(10000, || n + m); map(\"A\", \"VK_B\");";
    assert_eq!(keys(text), ["A"]);
    assert!(inside("let a = []; a.pad(10001, 1);").is_err());
    assert!(inside("let a = []; a.pad(4001, #{ b: 1 });").is_err());
    assert!(inside("let a = []; a.pad(5001, [1]);").is_err());
}

#[test]
fn constants_end_where_they_end() {
    let text = "const A = { 1; [1, 2] }; const B = (if A[0] == 1 { const C = [A, A]; C } else { 0 \
                });\nif B[1][1] == 2 { map(\"A\", \"VK_B\"); }";
    assert_eq!(keys(text), ["A"]);
}
