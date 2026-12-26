//! Programs that change keys. Two of them take the keys from each other. Only
//! names of this list are ever said; all others are forgotten at once.

/// The name of the file in small letters, and the name people know. Not checked
/// against the programs themselves.
///
/// Karabiner stands for its part that handles keys. It takes keyboards away
/// from macOS, so keyrx would get what it sends; that works, but nobody could
/// tell which of both changed a key.
const KNOWN: [(&str, &str); 9] = [
    ("karabiner_grabber", "Karabiner-Elements"),
    ("karabiner-core-service", "Karabiner-Elements"),
    ("kanata", "kanata"),
    ("kmonad", "KMonad"),
    ("keyhac", "Keyhac"),
    ("⌘英かな", "⌘英かな"),
    ("cmd-eikana", "⌘英かな"),
    ("bettertouchtool", "BetterTouchTool"),
    ("keyrx_daemon", "the old keyrx"),
];

/// Each name once, sorted, so that the same programs give the same list.
#[must_use]
pub fn names<'a>(files: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let known = |file: &str| {
        let name = file.rsplit('/').next().unwrap_or(file).to_lowercase();
        KNOWN.iter().find(|(known, _)| *known == name)
    };
    let names = files.into_iter().filter_map(known);
    let names: std::collections::BTreeSet<_> = names.map(|(_, name)| *name).collect();
    names.into_iter().map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::names;

    #[test]
    fn only_known_programs_are_said() {
        let files = ["/usr/local/bin/kanata", "/bin/kanata", "/x/secret-tool"];
        assert_eq!(names(files), ["kanata"]);
    }
}
