//! Both forms through one door, copies of scripts, and scripts in a process of
//! their own.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::process::Command;
use std::sync::Arc;

use keyrx_engine::{Keymap, RuleId};
use keyrx_profile::apart::{answer, load_apart};
use keyrx_profile::{
    editable_copy, load, load_text, same_meaning, write_editable_copy, CopyError, Form, Host,
    Loaded, NoFiles, Problem,
};

const SETTINGS: &str = "version = 1\n[[keyboard]]\n[keyboard.keys]\nCapsLock = \"Escape\"\n";
const SCRIPT: &str = "device_start(\"*\");\nmap(\"CapsLock\", \"VK_Escape\");\ndevice_end();\n";

/// An empty folder for one test.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("stdlib")).unwrap();
    folder
}

fn file(folder: &Path, name: &str, text: &str) -> PathBuf {
    let path = folder.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

fn texts(problems: &[Problem], folder: &Path) -> Vec<String> {
    let texts = problems.iter().map(|p| inside(&p.to_string(), folder));
    texts.collect()
}

fn place(loaded: &Loaded, rule: u32, folder: &Path) -> String {
    let place = loaded.places.of(0, RuleId(rule)).unwrap().to_string();
    inside(&place, folder)
}

/// Without the folder, and with the signs between folders that Linux has.
fn inside(text: &str, folder: &Path) -> String {
    let folder = format!("{}{MAIN_SEPARATOR}", folder.display());
    text.replace(&folder, "").replace(MAIN_SEPARATOR, "/")
}

#[test]
fn the_ending_decides_the_form() {
    let folder = folder("forms");
    let settings = load(&file(&folder, "a.toml", SETTINGS)).unwrap();
    let script = load(&file(&folder, "a.RHAI", SCRIPT)).unwrap();
    assert_eq!((settings.form, script.form), (Form::Settings, Form::Script));
    assert!(settings.form.editable() && !script.form.editable());
    assert!(same_meaning(&settings.keymap, &script.keymap));
    assert_eq!(place(&settings, 0, &folder), "a.toml:4");
    assert_eq!(place(&script, 0, &folder), "a.RHAI:2");

    let other = load(&file(&folder, "a.krx", "")).unwrap_err();
    let wanted = ["a.krx: the name of a profile ends in .toml or .rhai"];
    assert_eq!(texts(&other, &folder), wanted);
    let missing = load(&folder.join("b.rhai")).unwrap_err();
    assert_eq!(texts(&missing, &folder), ["b.rhai: there is no such file"]);
    std::fs::write(folder.join("c.rhai"), b"// a\n// \xff").unwrap();
    let bytes = load(&folder.join("c.rhai")).unwrap_err();
    let wanted = "c.rhai: the file is not UTF-8 text (line 2); save it as UTF-8";
    assert_eq!(texts(&bytes, &folder), [wanted]);
    let marked = file(&folder, "d.rhai", &format!("\u{feff}{SCRIPT}"));
    assert_eq!(load(&marked).unwrap().keymap, script.keymap);
}

#[test]
fn settings_report_all_problems_with_the_file() {
    let host = Host::only(Arc::new(NoFiles));
    let text = "version = 1\n[[keyboard]]\n[keyboard.keys]\nA = \"Esc\"\nCaps = \"A\"\n";
    let problems = load_text("x", text, Form::Settings, &host).unwrap_err();
    let places: Vec<_> = problems.iter().map(|p| p.place.to_string()).collect();
    assert_eq!(places, ["x:4", "x:5"]);
}

#[test]
fn notes_on_a_script_name_the_file_of_the_rule() {
    let folder = folder("notes");
    file(&folder, "stdlib/lib.rhai", "\n\nmap(\"A\", \"MD_05\");");
    let text = "device_start(\"*\");\nmap(\"B\", \"VK_C\");\nload(\"lib.rhai\");\ndevice_end();";
    let loaded = load(&file(&folder, "main.rhai", text)).unwrap();
    assert_eq!(place(&loaded, 1, &folder), "stdlib/lib.rhai:3");
    let wanted = "stdlib/lib.rhai:3: no rule is for layer \"md_05\", so switching it does nothing";
    assert_eq!(texts(&loaded.notes, &folder), [wanted]);
}

#[cfg(unix)]
#[test]
fn links_lead_to_scripts_only() {
    let (folder, away) = (folder("links"), folder("away"));
    file(&away, "mine.rhai", "map(\"A\", \"VK_B\");");
    file(&away, "secret", "password");
    std::os::unix::fs::symlink(away.join("mine.rhai"), folder.join("mine.rhai")).unwrap();
    std::os::unix::fs::symlink(away.join("secret"), folder.join("other.rhai")).unwrap();
    let with = |name: &str| {
        let text = format!("device_start(\"*\");\nload(\"{name}\");\ndevice_end();");
        load(&file(&folder, "main.rhai", &text))
    };
    assert!(with("mine.rhai").is_ok());
    let problems = with("other.rhai").unwrap_err();
    let wanted = "main.rhai:2: \"other.rhai\" cannot be loaded: it is a link out of the folder \
        to something that is not a .rhai file";
    assert_eq!(texts(&problems, &folder), [wanted]);
}

#[cfg(unix)]
#[test]
fn a_profile_can_be_a_link_to_a_profile_only() {
    let (folder, away) = (folder("link-main"), folder("link-away"));
    let text = "device_start(\"*\");\nmap(\"A\", \"VK_B\");\ndevice_end();";
    let link = |to: &str, name: &str| {
        let link = folder.join(name);
        std::os::unix::fs::symlink(away.join(to), &link).unwrap();
        load(&link)
    };
    file(&away, "mine.rhai", text);
    file(&away, "secret", "password: hunter2");
    assert!(link("mine.rhai", "a.rhai").is_ok());
    for (name, wanted) in [("b.rhai", ".rhai"), ("b.toml", ".toml")] {
        let problems = texts(&link("secret", name).unwrap_err(), &folder);
        let said = format!("{name}: this is a link to something that is not a {wanted} file");
        assert_eq!(problems, [said]);
    }
}

/// Every example, and one with everything the examples lack.
/// `test`: each one gets a folder of its own, for they run at the same time.
fn scripts(test: &str) -> Vec<PathBuf> {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut scripts: Vec<_> = std::fs::read_dir(examples)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| Form::of(path) == Some(Form::Script))
        .collect();
    let folder = folder(&format!("all-{test}"));
    file(
        &folder,
        "more.rhai",
        "map(\"J\", \"VK_K\");\nprint(\"hi\");",
    );
    let text = "device_start(\"usb*\"); map(\"A\", \"VK_B\"); device_end();\n\
        device_start(\"*\");\nwhen_start([\"IME\", \"MD_02\"]); load(\"more.rhai\"); when_end();\n\
        when_start([\"MD_02\", \"MD_01\"]); map(\"J\", \"LK_01\"); when_end();\n\
        when_start(\"MD_02\"); map(\"J\", with_mods(\"VK_A\", true, true, true, true));\n\
        when_end();\nwhen_not_start(\"LANG_ja\"); sequence(\"J\", [\"VK_A\", \"VK_A\"]);\n\
        when_not_end();\nwhen_device_start(\"*num*\"); one_shot(\"J\", \"VK_LShift\", 9);\n\
        when_device_end();\ntap_hold(\"X\", \"VK_X\", \"MD_02\", 180);\n\
        hands(\"left\", [\"6\", \"N\"]); chord_within(70);\n\
        chord([\"J\", \"K\"], \"MD_02\"); chord([\"K\", \"L\", \"J\"], with_ctrl(\"VK_C\"));\n\
        when_start([\"MD_02\", \"APP_code*\"]); chord([\"K\", \"J\"], \"VK_1\"); when_end();\n\
        when_app_start([\"mail\", \"Chat\", \"!*work*\"]); map(\"J\", \"VK_2\"); when_app_end();\n\
        tap_hold(\"V\", \"VK_V\", \"MD_01\", 180, #{ other_hand: true, pause: 90 });\n\
        one_shot(\"W\", \"VK_LAlt\", 0, #{ after: 300 });\n\
        tap_hold_timeout_only(\"Y\", \"VK_Y\", \"VK_LCtrl\", 200);\nhold_only(\"Z\", \"MD_01\");\n\
        exact_modifiers(); tap_hold(\"Q\", with_ctrl(\"VK_Q\"), \"MD_02\", #{ at_once: true });\n\
        tap_hold(\"E\", with_alt(\"VK_E\"), \"MD_02\", 150); tap_hold(\"R\", \"VK_R\", \"MD_02\");\n\
        when_start(\"HELD_Shift\"); map(\"T\", without_shift(\"VK_Quote\")); when_end();\n\
        when_not_start(\"HELD_Ctrl\"); map(\"T\", without_shift(with_alt(\"VK_1\"))); when_not_end();\n\
        map(\"J\", \"MD_00\");\ndevice_end();";
    scripts.push(file(&folder, "main.rhai", text));
    scripts
}

#[test]
fn an_editable_copy_does_the_same() {
    let host = Host::only(Arc::new(NoFiles));
    for path in scripts("an_editable_copy_does_the_same") {
        let script = load(&path).unwrap();
        let text = editable_copy(&script, "my\nscript.rhai").unwrap();
        assert!(text.starts_with("# Made from the script myscript.rhai.\n"));
        let copy = load_text("copy", &text, Form::Settings, &host).unwrap();
        assert!(same_meaning(&script.keymap, &copy.keymap), "{path:?}");
    }
}

#[test]
fn same_meaning_notices_what_matters() {
    let host = Host::only(Arc::new(NoFiles));
    let keymap = |text: &str| -> Keymap {
        let text = format!("device_start(\"*\");\n{text}\ndevice_end();");
        let loaded = load_text("x", &text, Form::Script, &host);
        loaded.unwrap().keymap
    };
    let when = |on: &str, to: &str| format!("when_start({on}); map(\"A\", \"{to}\"); when_end();");
    let layers = "map(\"X\", \"MD_01\"); map(\"Y\", \"MD_02\");";
    let (one, two) = (when("\"MD_01\"", "VK_1"), when("\"MD_02\"", "VK_2"));
    let first = keymap(&format!("{layers}{one}{two}"));
    assert!(same_meaning(&first, &first));
    for other in [
        format!("{layers}{two}{one}"),
        format!("{layers}{one}"),
        format!("{layers}{one}{}", when("\"MD_02\"", "VK_3")),
        format!("{layers}{one}{}", when("[\"MD_02\", \"MD_01\"]", "VK_2")),
        format!("map(\"X\", \"MD_02\"); map(\"Y\", \"MD_01\");{one}{two}"),
        format!("{layers}tap_hold(\"Z\", \"VK_Z\", \"MD_01\", 9);{one}{two}"),
        format!("chord_within(9);{layers}{one}{two}"),
        format!("hands(\"left\", [\"P\"]);{layers}{one}{two}"),
        format!("{layers}chord([\"A\", \"B\"], \"VK_1\");{one}{two}"),
    ] {
        assert!(!same_meaning(&first, &keymap(&other)), "{other}");
    }
    let held = |layer| {
        let hold = format!("tap_hold(\"Z\", \"VK_Z\", \"{layer}\", 9);");
        keymap(&format!("{layers}{one}{two}{hold}"))
    };
    assert!(!same_meaning(&held("MD_01"), &held("MD_02")));
    let chord = |keys, layer| keymap(&format!("{layers}{one}{two}chord({keys}, \"{layer}\");"));
    let ab = chord("[\"A\", \"B\"]", "MD_01");
    assert!(same_meaning(&ab, &chord("[\"B\", \"A\"]", "MD_01")));
    assert!(!same_meaning(&ab, &chord("[\"A\", \"B\"]", "MD_02")));
    assert!(!same_meaning(&ab, &chord("[\"A\", \"C\"]", "MD_01")));
}

#[test]
fn a_copy_never_replaces_a_file_and_is_never_a_script() {
    let folder = folder("copies");
    let script = file(&folder, "a.rhai", SCRIPT);
    let loaded = load(&script).unwrap();
    let to = folder.join("a.toml");
    write_editable_copy(&loaded, "a.rhai", &to).unwrap();
    assert!(same_meaning(&load(&to).unwrap().keymap, &loaded.keymap));
    std::fs::write(&to, "mine").unwrap();
    let again = write_editable_copy(&loaded, "a.rhai", &to);
    assert!(matches!(again, Err(CopyError::Exists)));
    assert_eq!(std::fs::read_to_string(&to).unwrap(), "mine");
    for name in ["a.rhai", "b.rhai", "b"] {
        let result = write_editable_copy(&loaded, "a.rhai", &folder.join(name));
        assert!(matches!(result, Err(CopyError::NotSettings)), "{name}");
    }
    assert_eq!(std::fs::read_to_string(&script).unwrap(), SCRIPT);
    assert!(!folder.join("b.rhai").exists());
}

const APART: &str = "KEYRX_APART";
const BEGIN: &str = "ANSWER:";

/// The child of the test below.
#[test]
fn child() {
    if let Some(path) = std::env::var_os(APART) {
        // Past the test harness, which prints around it.
        std::fs::write(
            format!("{}.answer", path.display()),
            answer(Path::new(&path)),
        )
        .unwrap();
    }
}

fn apart(path: &Path) -> Result<Loaded, Vec<Problem>> {
    let child = "KEYRX=\"$1\"; shift; \"$@\" >&2; cat \"$KEYRX.answer\"; rm \"$KEYRX.answer\"";
    let mut command = Command::new("sh");
    command.args(["-c", child, BEGIN]).arg(path);
    command.arg(std::env::current_exe().unwrap());
    command.args(["--exact", "child"]).env(APART, path);
    load_apart(&mut command, path)
}

#[cfg(unix)]
#[test]
fn a_script_read_in_another_process_is_the_same() {
    let folder = folder("apart");
    let mut paths = Vec::new();
    for (at, path) in scripts("a_script_read_in_another_process_is_the_same")
        .iter()
        .enumerate()
    {
        let copy = folder.join(format!("{at}.rhai"));
        let more = path.with_file_name("more.rhai");
        if more.exists() {
            std::fs::copy(more, folder.join("more.rhai")).unwrap();
        }
        std::fs::copy(path, &copy).unwrap();
        paths.push(copy);
    }
    paths.push(file(&folder, "s.toml", SETTINGS));
    for path in paths {
        let (here, there) = (load(&path).unwrap(), apart(&path).unwrap());
        assert!(same_meaning(&here.keymap, &there.keymap), "{path:?}");
        assert_eq!((here.form, &here.notes), (there.form, &there.notes));
        assert_eq!(here.places.files(), there.places.files());
        for (block, b) in there.keymap.blocks.iter().enumerate() {
            let original = &here.keymap.blocks[block];
            for (id, rule) in (0..).map(RuleId).zip(b.rules()) {
                let place = there.places.of(block, id).unwrap();
                assert_eq!(place.line, rule.line);
                let mut same = (0..).map(RuleId).zip(original.rules());
                let same = same.any(|(o, r)| {
                    r.key == rule.key && here.places.of(block, o) == Some(place.clone())
                });
                assert!(same, "{place}");
            }
        }
    }
    let wrong = file(&folder, "wrong.rhai", "map(\"A\", \"VK_B\");");
    assert_eq!(apart(&wrong).unwrap_err(), load(&wrong).unwrap_err());
    let silent = load_apart(&mut Command::new("true"), &wrong).unwrap_err();
    assert!(silent[0].message.contains("was stopped"));
    let nobody = load_apart(&mut Command::new("/no/such/program"), &wrong).unwrap_err();
    assert!(nobody[0].message.contains("another process"));
    let odd = load_apart(Command::new("echo").arg("[]"), &wrong).unwrap_err();
    assert!(odd[0].message.contains("makes no sense"));
}

#[cfg(unix)]
#[test]
fn a_child_that_hangs_is_stopped() {
    let start = std::time::Instant::now();
    let problems = load_apart(Command::new("sleep").arg("600"), Path::new("x")).unwrap_err();
    assert!(problems[0].message.contains("took too long"));
    assert!(start.elapsed().as_secs() < 60);
}
