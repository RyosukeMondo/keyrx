//! Why `/dev/uinput` cannot be opened, in words that help.
//!
//! Rules of udev for the same device overwrite each other, and the last one in
//! the order of their names wins: that of an older keyrx, or one from some guide.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;

use nix::unistd::{Gid, Group};

/// The later folder has the smaller say, as udev does it.
const FOLDERS: [&str; 4] = [
    "/etc/udev/rules.d",
    "/run/udev/rules.d",
    "/usr/local/lib/udev/rules.d",
    "/usr/lib/udev/rules.d",
];

/// More than any of these files needs.
const LONGEST: u64 = 1 << 20;

/// What to say when the device `node` could not be opened.
pub fn explain(node: &str, error: &std::io::Error) -> String {
    match error.kind() {
        ErrorKind::PermissionDenied => {
            let group = std::fs::metadata(node).map(|m| Gid::from_raw(m.gid()));
            let group = group.ok().and_then(|g| Group::from_gid(g).ok()?);
            denied(
                group.map(|g| g.name).as_deref(),
                rule(&read_rules()).as_deref(),
            )
        }
        ErrorKind::NotFound => {
            format!("{error}; the kernel module is missing: `modprobe uinput`")
        }
        _ => error.to_string(),
    }
}

fn denied(group: Option<&str>, rule: Option<&str>) -> String {
    let group = group.unwrap_or("(unknown)");
    let by = rule.map_or_else(String::new, |file| format!(", as {file} says"));
    format!(
        "no right to use it. It belongs to the group `{group}`{by}. That file can stay: give \
         the group to the service, with `systemctl edit keyrx@NAME` and the two lines \
         `[Service]` and `SupplementaryGroups={group}`"
    )
}

/// The rules by the name of their file, each with its place.
type Rules = BTreeMap<String, (String, String)>;

fn read_rules() -> Rules {
    let mut rules = Rules::new();
    for folder in FOLDERS {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            let is_short = std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() < LONGEST);
            if !name.ends_with(".rules") || rules.contains_key(&name) || !is_short {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            rules.insert(name, (path.to_string_lossy().into_owned(), text));
        }
    }
    rules
}

/// The file with the last word on the group.
fn rule(rules: &Rules) -> Option<String> {
    let decides = |text: &str| {
        let mut lines = text
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'));
        lines.any(|line| line.contains("uinput") && line.contains("GROUP"))
    };
    let mut last = rules.values().rev();
    let (path, _) = last.find(|(_, text)| decides(text))?;
    Some(path.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_rule_that_sets_the_group_is_named() {
        let ours = include_str!("../system/70-keyrx.rules");
        let old = include_str!("../../../keyrx_daemon/udev/99-keyrx.rules");
        let file = |name: &str, text: &str| {
            let path = format!("/etc/udev/rules.d/{name}");
            (name.to_owned(), (path, text.to_owned()))
        };
        let mut rules = Rules::from([
            file("70-keyrx.rules", ours),
            file("99-other.rules", "# KERNEL==\"uinput\", GROUP=\"x\""),
        ]);
        let named = |rules: &Rules| rule(rules).unwrap_or_default();
        assert_eq!(named(&rules), "/etc/udev/rules.d/70-keyrx.rules");
        rules.extend([file("99-keyrx.rules", old)]);
        assert_eq!(named(&rules), "/etc/udev/rules.d/99-keyrx.rules");
        let said = denied(Some("uinput"), rule(&rules).as_deref());
        assert!(said.contains("99-keyrx.rules") && said.contains("SupplementaryGroups=uinput"));
    }

    /// Whoever wins, the service is in the group: see the unit.
    #[test]
    fn the_unit_has_the_group_of_every_rule_of_keyrx() {
        let unit = include_str!("../system/keyrx@.service");
        let made = include_str!("../system/keyrx.sysusers");
        let mut groups = unit
            .lines()
            .filter_map(|l| l.strip_prefix("SupplementaryGroups="));
        let groups = groups.next().unwrap_or_default();
        assert_eq!(groups, "input keyrx uinput");
        for group in ["keyrx", "uinput"] {
            assert!(
                made.contains(&format!("\ng {group} -")),
                "{group} may be missing"
            );
        }
    }
}
