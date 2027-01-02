#![allow(clippy::unwrap_used)]
use super::*;

const SOURCE:&str="\u{feff}# notes\r\nversion = 1\r\n[[keyboard]]\r\nmatch = \"*\"\r\n[keyboard.keys]\r\nB = \"Enter\" # keep this\r\n";
fn request(now: Value) -> String {
    json!([{"what":"rule","match":"*","key":"B","was":{"do":"keys","keys":["Enter"]},"now":now}])
        .to_string()
}
#[test]
fn no_rewrite_on_comment_loss_unknown_syntax_or_bad_key() {
    let data = request(json!({"do":"keys","keys":["Right"]}));
    assert_eq!(
        change(SOURCE, &data).unwrap(),
        SOURCE.replace("Enter", "Right")
    );
    assert!(change(SOURCE, &request(Value::Null)).is_err());
    assert!(change(SOURCE, &request(json!({"do":"keys","keys":["Unknown"]}))).is_err());
    assert!(change(&format!("{SOURCE}future = {{other = 1}}"), &data).is_err());
}
#[test]
fn same_folder_writers_serialize_and_external_changes_survive() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("daily");
    fs::write(&path, SOURCE).unwrap();
    let draft = Draft {
        path: path.clone(),
        revision: 1,
        attempt: 1,
        before: SOURCE.to_owned(),
        after: SOURCE.replace("Enter", "Left"),
        restore: None,
    };
    let busy = guard(folder.path()).unwrap();
    assert!(draft.commit().is_err());
    drop(busy);
    draft.commit().unwrap();
    assert_eq!(read(&backup(&path)).unwrap(), SOURCE);
    assert!(draft.commit().is_err());
    assert_eq!(read(&path).unwrap(), draft.after);
    let undo = Draft {
        before: draft.after,
        after: draft.before,
        restore: Some(0),
        ..draft
    };
    fs::write(backup(&path), "external").unwrap();
    assert!(undo.commit().is_err());
    assert_eq!(read(&path).unwrap(), undo.before);
}
#[test]
fn interrupted_backup_and_failed_main_replace_keep_all_five_choices() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("profile");
    for n in 1..=7 {
        fs::write(&path, n.to_string()).unwrap();
        preserve(&path, &n.to_string()).unwrap();
    }
    let previous = ["6", "5", "4", "3", "2"];
    assert_eq!(history(&path, "7").unwrap(), previous);
    // Repeating after an interruption must not push out any generation.
    preserve(&path, "7").unwrap();
    assert_eq!(history(&path, "7").unwrap(), previous);
    fs::write(&path, "8").unwrap();
    assert_eq!(generation(&path, "8", 4).unwrap(), "3");
    let archive = path.with_extension("keyrx-history");
    fs::rename(&archive, folder.path().join("saved")).unwrap();
    fs::create_dir(&archive).unwrap();
    assert!(preserve(&path, "8").is_err());
    assert_eq!(read(&backup(&path)).unwrap(), "7");
    assert_eq!(read(&path).unwrap(), "8");
}

#[cfg(unix)]
#[test]
fn never_follow_link_for_either_file() {
    let folder = tempfile::tempdir().unwrap();
    let real = folder.path().join("real");
    let link = folder.path().join("link");
    fs::write(&real, SOURCE).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert!(read(&link).is_err());
    assert!(put(&link, "no", None).is_err());
    assert_eq!(read(&real).unwrap(), SOURCE);
}

/// What `keyrx-setup` of Linux gives a new user has to take the first key.
#[test]
fn the_first_layout_of_linux_can_be_edited_and_keeps_its_words() {
    let first = include_str!("../../../../os-linux/system/first-layout");
    let data = json!([{"what":"rule","match":"*","key":"CapsLock","was":null,
        "now":{"do":"keys","keys":["Escape"]}}]);
    let after = change(first, &data.to_string()).unwrap();
    assert!(after.starts_with(first.trim_end()), "{after}");
    assert!(after.contains("CapsLock = \"Escape\""), "{after}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_file_is_only_read_when_nobody_else_can_write_it() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("daily");
    fs::write(&path, SOURCE).unwrap();
    let own_group = fs::metadata(&path).map(|m| m.gid() == m.uid()).unwrap();
    for (mode, fine) in [
        (0o600, true),
        (0o644, true),
        // The group is this user alone, as `useradd` of most systems makes it.
        (0o664, own_group),
        (0o646, false),
        (0o666, false),
    ] {
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(regular(&path).is_ok(), fine, "{mode:o}");
    }
}
