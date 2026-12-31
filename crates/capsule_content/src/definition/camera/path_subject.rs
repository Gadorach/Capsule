use serde::{Deserialize, Serialize};

/// What a camera can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathSubject {
    /// The unit it follows the rest of the time.
    Own,
    /// The unit the battle is about.
    Marked,
    /// The part of a unit that who asks for it wants to show.
    Asked,
}
