use serde::{Deserialize, Serialize};

/// Part of a unit an action takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionLayer {
    /// The whole unit: the action replaces the current one.
    #[default]
    Whole,
    /// The upper body only: the current action goes on with the legs.
    Upper,
}
