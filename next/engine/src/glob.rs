//! Keyboard name patterns: `*` matches anything, case is ignored.

/// Whether `pattern` matches the whole of `name`.
pub fn matches(name: &str, pattern: &str) -> bool {
    let (name, pattern) = (name.as_bytes(), pattern.as_bytes());
    let (mut n, mut p) = (0, 0);
    // Where to go on after the last `*` if the literal after it fails.
    let mut retry: Option<(usize, usize)> = None;
    while let Some(&c) = name.get(n) {
        match pattern.get(p) {
            Some(b'*') => {
                p += 1;
                retry = Some((n + 1, p));
            }
            Some(q) if q.eq_ignore_ascii_case(&c) => {
                n += 1;
                p += 1;
            }
            _ => match retry {
                Some((from, after)) => {
                    n = from;
                    p = after;
                    retry = Some((from + 1, after));
                }
                None => return false,
            },
        }
    }
    pattern
        .get(p..)
        .unwrap_or_default()
        .iter()
        .all(|&c| c == b'*')
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn patterns() {
        for (name, pattern) in [
            ("", "*"),
            ("USB Keyboard", "usb keyboard"),
            ("USB Keyboard", "usb*"),
            ("USB Keyboard", "*KEYBOARD"),
            ("my numpad 2", "*NumPad*"),
            ("usb-num-kbd", "usb*num*kbd"),
            ("aab", "*ab"),
        ] {
            assert!(matches(name, pattern), "{name} {pattern}");
        }
        for (name, pattern) in [
            ("USB Keyboard", "*mouse*"),
            ("abc", "abcd"),
            ("abcd", "abc"),
            ("ab", "ab*b"),
            ("x", ""),
        ] {
            assert!(!matches(name, pattern), "{name} {pattern}");
        }
    }
}
