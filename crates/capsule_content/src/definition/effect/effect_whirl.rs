use serde::{Deserialize, Serialize};

/// Pieces that go around the Y axis of an effect, each one starting again from elsewhere once its time is over.
///
/// Chance chooses each number between two limits, where each piece starts, and how it is turned around Y.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EffectWhirl {
    /// Position of the piece in the scene.
    pub piece: usize,
    /// Moment of its colours, or nothing for the one that has the number of its team.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<f32>,
    /// Number of pieces.
    pub count: usize,
    /// Ticks each one lasts, those that are left ending theirs once nothing makes the effect any more.
    pub ticks: u32,
    /// Distance from the axis.
    pub distances: [f32; 2],
    /// Distance along the axis.
    pub heights: [f32; 2],
    /// How much they go around the axis in each tick, in degrees.
    pub turn: f32,
    /// What is added to it as long as something makes the effect, unless its unit tells how much, in degrees.
    pub made_turn: f32,
    /// What they are stretched by along their axes, by moment: the tick, then the three numbers.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sizes: Vec<[f32; 4]>,
}
