use std::fmt;
use std::str::FromStr;

/// The password of an account, which never leaves the computer.
#[derive(Clone, PartialEq, Eq)]
pub struct Password(String);

/// A text cannot be a password.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "a password has {length} characters, and between {} and {} are allowed",
    Password::SHORTEST,
    Password::LONGEST
)]
pub struct PasswordError {
    /// Its number of characters.
    pub length: usize,
}

impl Password {
    /// Fewest characters of a password.
    pub const SHORTEST: usize = 8;
    /// Most characters of a password.
    pub const LONGEST: usize = 64;

    /// The password.
    pub(super) const fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

impl FromStr for Password {
    type Err = PasswordError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let length = text.chars().count();
        if !(Self::SHORTEST..=Self::LONGEST).contains(&length) {
            return Err(PasswordError { length });
        }
        Ok(Self(text.to_owned()))
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Password").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_is_long_enough_and_is_never_shown() {
        assert_eq!("seven77".parse::<Password>(), Err(PasswordError { length: 7 }));
        assert_eq!(
            "a".repeat(65).parse::<Password>(),
            Err(PasswordError { length: 65 })
        );
        let password: Password = "un secret".parse().expect("a password");
        assert!(!format!("{password:?}").contains("secret"));
    }
}
