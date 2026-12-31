use serde::{Deserialize, Serialize};

/// A colour added to all those of a unit, which changes with time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlowDefinition {
    /// The colours it goes through, in the order of their ticks.
    pub keys: Vec<GlowKey>,
    /// Position of the key it goes back to each time it reaches the last one, if it does not end there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeats_from: Option<usize>,
}

/// What the colour added to a unit is at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlowKey {
    /// Ticks since the start.
    pub tick: f32,
    /// The colour, each component going from 0 to 1.
    pub colour: [f32; 3],
}
