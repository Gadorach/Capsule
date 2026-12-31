use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{ReactionStyle, RollStyle};

/// What a borg stands before it reacts to the hits.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Resilience {
    /// What the hits take before they interrupt the borg.
    pub poise: f32,
    /// What the hits take before the borg falls.
    pub balance: f32,
    /// How the borg shows that it is interrupted.
    pub reaction: ReactionStyle,
    /// How it moves when it lies on the ground and is asked to go somewhere.
    pub roll: RollStyle,
    /// How fast it does it, compared with the usual borg.
    pub roll_pace: f32,
    /// Whether it stays behind what guards it when a hit is too much for that.
    pub keeps_guard: bool,
    /// Curve of the damage it takes by handicap of its team.
    pub handicap_curve: usize,
    /// Curve of the damage it takes by share of its hit points it has lost.
    pub health_curve: usize,
    /// Curve of the damage it takes by share of its energy its team has lost.
    pub energy_curve: usize,
    /// Names of the conditions no hit gives it, and of the other things it withstands.
    pub withstands: BTreeSet<String>,
}
