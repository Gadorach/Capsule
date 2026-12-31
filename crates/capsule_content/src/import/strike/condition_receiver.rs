use serde::Deserialize;

/// Who receives the condition a strike gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionReceiver {
    /// The one that is hit.
    #[default]
    Struck,
    /// The one that hits.
    Striker,
}
