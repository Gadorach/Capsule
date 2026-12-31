use serde::{Deserialize, Serialize};

/// The button that makes an attack go on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StageButton {
    /// The attack button.
    #[default]
    Attack,
    /// The special button.
    Special,
    /// The one that starts the attack.
    Own,
}
