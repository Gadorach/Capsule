use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Position of something in a list, from 0, which can be the name of a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ListPosition(pub usize);

/// The text is not the position of anything.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{text}` is not a position: use a whole number from 0")]
pub struct InvalidListPosition {
    /// The rejected text.
    pub text: String,
}

impl TryFrom<String> for ListPosition {
    type Error = InvalidListPosition;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let position = text.parse().map(Self);
        position.map_err(|_| InvalidListPosition { text })
    }
}

impl From<ListPosition> for String {
    fn from(position: ListPosition) -> Self {
        position.0.to_string()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn a_position_names_a_field() {
        let written = "2 = true\n10 = false\n";
        let read: BTreeMap<ListPosition, bool> = toml::from_str(written).expect("valid positions");
        assert_eq!(read, [(ListPosition(2), true), (ListPosition(10), false)].into());
        assert_eq!(toml::to_string(&read).as_deref(), Ok(written));
        assert!(toml::from_str::<BTreeMap<ListPosition, bool>>("first = true").is_err());
    }
}
