use serde::{Deserialize, Serialize};

use super::{FlightSlowing, PlanNumber};

/// How a unit flies straight at its target, up or down.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageFlight {
    /// Distance covered in a tick, at most when the way takes a time, or nothing for the speed that time gives.
    pub speed: Option<PlanNumber>,
    /// Ticks the way takes, which gives a lower speed when the way is short.
    pub way_ticks: Option<f32>,
    /// Share of the way to the target the unit goes in that time.
    #[serde(default = "StageFlight::all")]
    pub way_share: f32,
    /// Share of its range the unit goes in that time without a target.
    #[serde(default = "StageFlight::all")]
    pub blind_share: f32,
    /// Speed won in a tick from a standstill, or 0 to fly at once at full speed.
    #[serde(default)]
    pub gain: f32,
    /// Share of its speed the unit keeps from a tick to the next one.
    #[serde(default = "StageFlight::all")]
    pub kept: f32,
    /// Whether it only flies as long as its sequence makes it aim, going on with that speed then.
    #[serde(default)]
    pub while_aiming: bool,
    /// Speed the unit never goes under as it slows down.
    #[serde(default)]
    pub least: f32,
    /// Largest turn of its way to the target in a tick, in degrees, or nothing to fly where it looks.
    pub steers: Option<f32>,
    /// Height under the target it steers to.
    #[serde(default)]
    pub below: f32,
    /// How it slows down near its target, instead of winning speed.
    pub slows: Option<FlightSlowing>,
}

impl StageFlight {
    /// What a flight keeps whole unless its definition tells otherwise.
    const fn all() -> f32 {
        1.0
    }
}
