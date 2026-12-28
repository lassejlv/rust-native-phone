use std::{error::Error, fmt};

/// The phone refused to keep or return a secret, for example because it is locked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretError {
    message: String,
}

impl SecretError {
    /// Describe what went wrong. Platforms do this themselves; it's here for tests.
    ///
    /// The description must not contain the secret.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for SecretError {}
