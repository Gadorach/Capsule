use serde::Deserialize;

use super::RecordForm;
use crate::definition::effect::{PieceFacing, SharedSpin};

/// Records of the disc that each become a piece of an effect.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectRecords {
    /// Name of their table in the region profile.
    pub table: String,
    /// Position of the first one.
    #[serde(default)]
    pub first: u32,
    /// Number of records.
    #[serde(default = "alone")]
    pub count: u32,
    /// Where each number is in a record.
    #[serde(default)]
    pub form: RecordForm,
    /// Whether each one only starts once the previous one is over, from the size where this one ends.
    #[serde(default)]
    pub in_turn: bool,
    /// Ticks before each copy of them appears.
    #[serde(default = "at_once")]
    pub delays: Vec<u32>,
    /// Ticks of their life that have already gone when they appear.
    #[serde(default)]
    pub started: u32,
    /// Ticks they last, instead of what the records say.
    #[serde(default)]
    pub ticks: Option<u32>,
    /// Share of them that is seen, by moment, instead of what the records say.
    #[serde(default)]
    pub opacities: Vec<[f32; 2]>,
    /// What their size is multiplied by in turn from one tick to the next.
    #[serde(default)]
    pub pulse: Vec<[f32; 3]>,
    /// Distance they go up in each tick, whatever the size of their effect.
    #[serde(default)]
    pub rise: f32,
    /// Whether chance chooses how they are turned around each of their axes.
    #[serde(default)]
    pub any_turn: [bool; 3],
    /// How they turn in each tick around each of their axes, in degrees.
    #[serde(default)]
    pub spin: [f32; 3],
    /// What chance adds to these turns.
    #[serde(default)]
    pub shared_spin: Option<SharedSpin>,
    /// How they face the camera, or nothing when they keep the axes of their place.
    #[serde(default)]
    pub facing: Option<PieceFacing>,
    /// Moment of their colours, or nothing for the one that has the number of their team.
    #[serde(default)]
    pub frame: Option<f32>,
}

const fn alone() -> u32 {
    1
}

fn at_once() -> Vec<u32> {
    vec![0]
}
