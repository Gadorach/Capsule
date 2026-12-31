use serde::{Deserialize, Serialize};

/// What a strike makes its victim do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ReactionDefinition {
    /// Throws the victim to the ground.
    pub knocks_down: bool,
    /// Always counts as a low hit.
    pub is_low: bool,
    /// Never counts as a low hit.
    pub is_high: bool,
    /// Turns the victim to the side.
    pub is_sideways: bool,
    /// Never turns the victim to the side.
    pub is_straight: bool,
    /// Uses the reaction kept for special strikes.
    pub is_special: bool,
    /// Interrupts the victim whatever its poise, when it also knocks down.
    pub is_forced: bool,
}
