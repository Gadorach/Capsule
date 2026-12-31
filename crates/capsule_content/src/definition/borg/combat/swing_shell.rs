use serde::{Deserialize, Serialize};

use super::SwingHit;

/// A volume of a swing that can be struck or aimed at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwingShell {
    /// Where it is and how long, with the strike that says whom it stops.
    #[serde(flatten)]
    pub hit: SwingHit,
    /// Whether it stops what comes at it before anything behind it is struck.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guards: bool,
    /// Whether the units can aim at what carries it, when it is something a unit has shot.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_target: bool,
    /// Whether the units that look for another target pass it over: they only aim at it when it is the nearest.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_passed_over: bool,
    /// Whether nothing can strike it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_untouchable: bool,
}
