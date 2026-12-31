use serde::{Deserialize, Serialize};

/// Where an effect is on something that is struck, which it follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StruckSpot {
    /// At the contact, its Z axis along the height of what is struck.
    #[default]
    Surface,
    /// At the contact, its Z axis away from the centre of what is struck.
    Away,
    /// At the centre of what is struck, its Z axis towards the contact.
    Centre,
    /// Where what is struck is, turned like it.
    Whole,
}

impl StruckSpot {
    /// Tells whether nothing has to be said about it.
    #[must_use]
    pub fn is_usual(&self) -> bool {
        *self == Self::default()
    }
}
