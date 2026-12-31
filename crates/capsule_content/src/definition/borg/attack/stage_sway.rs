use serde::{Deserialize, Serialize};

/// How a unit goes up and down as it floats, on top of its own movement.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageSway {
    /// Highest speed it goes up and down at, for a unit of the usual size.
    pub speed: f32,
    /// Moment of the sway it starts at, in degrees, 0 being where it goes up the fastest.
    pub start: f32,
    /// Part of the sway in a tick, in degrees.
    pub turn: f32,
    /// Share of that speed it starts with.
    #[serde(default = "whole")]
    pub first_share: f32,
    /// Ticks it takes to sway as much as it can.
    #[serde(default)]
    pub growing_ticks: u32,
    /// Whether it goes on from the stage before.
    #[serde(default)]
    pub goes_on: bool,
}

const fn whole() -> f32 {
    1.0
}
