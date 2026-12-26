//! Core domain crate for the Rust project template.
//!
//! Keep business logic and domain types here, independent from CLI, HTTP, or
//! storage adapters so architecture boundaries are enforced by Cargo.

use std::fmt;

/// Domain error returned when constructing a greeting target fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The provided target name was empty or contained only whitespace.
    EmptyName,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => f.write_str("name must not be empty"),
        }
    }
}

impl std::error::Error for Error {}

/// Formats a greeting message for a validated non-empty target name.
///
/// # Errors
///
/// Returns [`Error::EmptyName`] if `name` is empty or whitespace-only.
#[must_use = "the formatted greeting should be used or displayed"]
pub fn greet(name: &str) -> Result<String, Error> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(Error::EmptyName);
    }

    Ok(format!("Hello, {trimmed}!"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greet_trims_and_formats() {
        let message = greet("  Rust  ").expect("valid name should succeed");
        assert_eq!(message, "Hello, Rust!");
    }

    #[test]
    fn greet_rejects_empty_name() {
        assert_eq!(greet("   "), Err(Error::EmptyName));
    }
}
