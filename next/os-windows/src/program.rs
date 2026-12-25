//! The name of a program, as a rule asks for it.

/// The file without its folder and without `.exe`: `firefox`, `Code`.
#[must_use]
pub fn name_of(path: &str) -> Option<String> {
    let file = path.rsplit(['\\', '/']).next()?;
    let name = match file.rsplit_once('.') {
        Some((name, end)) if end.eq_ignore_ascii_case("exe") => name,
        _ => file,
    };
    (!name.is_empty()).then(|| name.to_owned())
}

/// Windows shows programs of its store in windows of this one.
#[must_use]
pub fn is_a_frame(name: &str) -> bool {
    name.eq_ignore_ascii_case("ApplicationFrameHost")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_asks_for_the_file_without_its_end() {
        for (path, name) in [
            (r"C:\Program Files\Mozilla Firefox\firefox.exe", "firefox"),
            (r"C:\a.b\My Tool 2.0.EXE", "My Tool 2.0"),
            (r"C:\a\odd.com", "odd.com"),
            ("plain", "plain"),
        ] {
            assert_eq!(name_of(path).as_deref(), Some(name), "{path}");
        }
        assert_eq!(name_of(r"C:\a\.exe"), None);
        assert_eq!(name_of(""), None);
        assert!(is_a_frame("applicationframehost") && !is_a_frame("firefox"));
    }
}
