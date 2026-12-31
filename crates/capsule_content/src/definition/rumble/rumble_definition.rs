use serde::{Deserialize, Serialize};

/// How the controllers vibrate.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RumbleDefinition {
    /// Ticks a controller can follow patterns without a pause.
    pub longest_ticks: u32,
    /// Ticks of the rest it takes then.
    pub rest_ticks: u32,
    /// The patterns, by number.
    pub rows: Vec<RumblePattern>,
}

/// What a controller does once.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RumblePattern {
    /// The steps, in order.
    pub steps: Vec<RumbleStep>,
}

/// A part of a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RumbleStep {
    /// Whether the controller vibrates.
    pub shakes: bool,
    /// How long, in ticks.
    pub ticks: u32,
}
