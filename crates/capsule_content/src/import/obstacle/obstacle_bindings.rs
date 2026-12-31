use std::collections::BTreeMap;

use serde::Deserialize;

/// How the disc becomes what stands on the stages.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstacleBindings {
    /// Lists of the usual stage.
    pub lists: u32,
    /// Lists of the other stages, by their number.
    #[serde(default)]
    pub lists_of: BTreeMap<String, u32>,
    /// Piece of a scene that shows the obstacle.
    pub piece: usize,
    /// Piece of a scene that lies under it.
    pub base: usize,
    /// How far under the floor the top of a broken obstacle starts to rise from.
    pub return_depth: f32,
    /// Ticks a broken obstacle takes to rise.
    pub rise_ticks: u32,
}
