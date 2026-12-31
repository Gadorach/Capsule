use serde::{Deserialize, Serialize};

/// When the others can stand on a borg that has parts for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CarryRule {
    /// While it is large enough for the rules of the battle.
    #[default]
    Large,
    /// Whatever its size.
    Always,
    /// Not at all.
    Never,
}
