use serde::{Deserialize, Serialize};

/// When a part of the body that has been lost is there again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartReturn {
    /// In the next tick.
    AtOnce,
    /// As soon as there is a shot of this ammunition.
    Loaded(String),
    /// As soon as there are all the shots of this ammunition.
    Full(String),
    /// After this number of ticks.
    After(u32),
}
