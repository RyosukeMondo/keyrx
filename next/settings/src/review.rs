use std::fmt::Write as _;
use std::io;

/// Generate a one-use capability.
/// # Errors
/// Fails if the OS cannot provide randomness.
pub fn new_token() -> io::Result<String> {
    let mut bytes = [0; 32];
    getrandom::getrandom(&mut bytes).map_err(|_| io::Error::other("No random bytes"))?;
    let mut token = String::with_capacity(64);
    for byte in bytes {
        write!(token, "{byte:02x}").map_err(io::Error::other)?;
    }
    Ok(token)
}

/// Only the latest reviewed edit or restore is eligible for confirmation.
/// A native confirmation may poll the plan before consuming it.
pub struct Review<T> {
    ticket: String,
    plan: T,
}

impl<T> Review<T> {
    /// # Errors
    /// Refuse to issue a draft when randomness is unavailable.
    pub fn issue(plan: T) -> io::Result<(String, Self)> {
        let ticket = new_token()?;
        Ok((ticket.clone(), Self { ticket, plan }))
    }

    #[must_use]
    pub fn matches(&self, ticket: &[u8]) -> bool {
        self.ticket.as_bytes() == ticket
    }

    #[must_use]
    pub fn plan(&self) -> &T {
        &self.plan
    }

    pub fn consume(self, ticket: &[u8]) -> Option<T> {
        self.matches(ticket).then_some(self.plan)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receipts_are_private_to_the_reviewed_transaction() -> io::Result<()> {
        let (ticket, first) = Review::issue(1)?;
        let (_, other) = Review::issue(2)?;
        assert_eq!(other.consume(ticket.as_bytes()), None);
        assert_eq!(first.consume(ticket.as_bytes()), Some(1));
        Ok(())
    }
}
