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
