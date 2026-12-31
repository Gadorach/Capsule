use std::collections::BTreeMap;

use serde::Deserialize;

use crate::definition::StageReturns;
use crate::import::obstacle::ObstacleBindings;

/// How the disc becomes stages.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageBindings {
    /// Position of the model in the container of a stage.
    pub model_entry: usize,
    /// Position of the floor in the container of a stage.
    pub floor_entry: usize,
    /// Position of the walls in the container of a stage.
    pub walls_entry: usize,
    /// Position of the ceiling in the container of a stage.
    pub ceiling_entry: usize,
    /// Piece of the model of a stage that a camera under the floor sees through.
    pub ground: usize,
    /// Piece of the model of a stage that goes with the cameras.
    pub sky: usize,
    /// Numbers of the stages whose sky stays at its place.
    pub still_skies: Vec<u32>,
    /// How many pieces every stage starts with, its decor coming after them.
    pub plain_pieces: usize,
    /// Half of the side of the square units stay in.
    pub half_extent: f32,
    /// Places of each team in the list of the places units come back at.
    pub return_places: u32,
    /// Where else units come back, by the number of the stage.
    pub returns: BTreeMap<String, StageReturns>,
    /// For what stands on the stages.
    pub obstacles: ObstacleBindings,
}
