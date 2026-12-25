//! The name of a program, by the file it runs.

/// The application a file belongs to, as people know it: `Safari` for
/// `/Applications/Safari.app/Contents/MacOS/Safari`. The outermost one, since
/// programs have helpers inside. Without an application, the name of the file.
#[must_use]
pub fn application(file: &str) -> &str {
    let mut parts = file.split('/');
    let app = parts.find_map(|part| part.strip_suffix(".app"));
    app.unwrap_or_else(|| file.rsplit('/').next().unwrap_or(file))
}

#[cfg(test)]
mod tests {
    use super::application;

    #[test]
    fn people_know_programs_by_the_name_of_the_application() {
        for (file, name) in [
            ("/Applications/Safari.app/Contents/MacOS/Safari", "Safari"),
            (
                "/Applications/Code.app/Contents/Frameworks/Code Helper.app/Contents/MacOS/x",
                "Code",
            ),
            ("/usr/bin/login", "login"),
            ("", ""),
        ] {
            assert_eq!(application(file), name);
        }
    }
}
