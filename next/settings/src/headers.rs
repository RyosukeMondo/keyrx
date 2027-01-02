//! Which requests are ones of the page: what their headers say.
use httparse::Header;

use crate::{BAD, DENIED};

// Reject repeated fields even if their names differ only in case.
pub fn field<'a>(headers: &[Header<'a>], name: &str) -> Result<Option<&'a [u8]>, &'static str> {
    let mut found = headers.iter().filter(|h| h.name.eq_ignore_ascii_case(name));
    let value = found.next().map(|h| h.value);
    if found.next().is_some() {
        return Err(BAD);
    }
    Ok(value)
}

pub fn check_framing(headers: &[Header<'_>]) -> Result<(), &'static str> {
    for name in ["Transfer-Encoding", "Trailer", "Expect", "Upgrade"] {
        if field(headers, name)?.is_some() {
            return Err(BAD);
        }
    }
    if !matches!(field(headers, "Content-Length")?, None | Some(b"0")) {
        return Err(BAD);
    }
    Ok(())
}

pub fn check_get(
    headers: &[Header<'_>],
    site: Option<&[u8]>,
    origin: bool,
) -> Result<(), &'static str> {
    let mode = field(headers, "Sec-Fetch-Mode")?;
    let dest = field(headers, "Sec-Fetch-Dest")?;
    match site {
        Some(b"same-origin") => Ok(()),
        None if origin => Ok(()),
        // Opening the URL from the desktop has no referring site. Older
        // browsers may omit all three fetch metadata fields.
        None | Some(b"none")
            if !origin
                && matches!(mode, None | Some(b"navigate"))
                && matches!(dest, None | Some(b"document")) =>
        {
            Ok(())
        }
        _ => Err(DENIED),
    }
}
