use serde::{Deserialize, Serialize};

use super::{SharedSpin, ThrownPiece};

/// Pieces thrown in every direction, which fade once they are far enough, if they fade.
///
/// Chance chooses each number between two limits.
/// The distances are those of a usual size.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EffectSpray {
    /// Position of the piece in the scene.
    pub piece: usize,
    /// Positions chance chooses the one of each piece from instead, a piece written twice being chosen twice as often.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<usize>,
    /// Whether each team has its own piece, from this one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_by_team: bool,
    /// Moment of its colours.
    pub frame: f32,
    /// The pieces themselves, instead of some that leave from the centre in a way chance chooses.
    ///
    /// Each one goes away from the centre along the axes of the stage, and is turned as the effect is.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub thrown: Vec<ThrownPiece>,
    /// Ticks before they appear.
    pub delay: u32,
    /// Fewest and most pieces.
    pub count: [u32; 2],
    /// Axes chance turns the way of each piece around, X first, which is otherwise the Z axis of the stage.
    pub any_turn: [bool; 3],
    /// Distance from the centre they appear at.
    pub start: f32,
    /// Distance they cover in the first tick.
    pub speeds: [f32; 2],
    /// Distances chance chooses this one from instead.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub speed_choices: Vec<f32>,
    /// Share of this distance that each tick adds to the next one.
    pub gain: f32,
    /// What each tick adds to the distance they fall in the next one.
    pub fall: f32,
    /// How they tumble, from any turn around the same axes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tumble: Option<SharedSpin>,
    /// How far above them the floor of the stage that ends them can be, if it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub floor_step: Option<f32>,
    /// Distance from the centre where they start to fade.
    pub distances: [f32; 2],
    /// Share of them that is lost in each tick from there.
    pub fading: f32,
    /// Most ticks they last, if there is a limit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticks: Option<u32>,
    /// Tick from which they fade until this limit, if they do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fades_from: Option<u32>,
    /// What their size is multiplied by.
    pub sizes: [f32; 2],
    /// How they are stretched along their way when they appear, facing the camera, if they are.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trail: Option<SprayTrail>,
}

/// How the pieces of a spray are stretched along their way.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SprayTrail {
    /// What their length is multiplied by when they appear.
    pub lengths: [f32; 2],
    /// Number of times the distance where they start to fade after which nothing would be left of this length.
    pub reach: f32,
}
