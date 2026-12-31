use serde::{Deserialize, Serialize};

/// Distances to the target at which a borg attacks in a way or another.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AttackRanges {
    /// Longest distance of the shots.
    pub shot: f32,
    /// Longest distance of what the borg does for an ally.
    pub aid: f32,
    /// Distance under which the borg strikes instead of shooting, on the ground.
    pub near: f32,
    /// The same distance in the air.
    pub near_in_air: f32,
    /// The same distance during a boost.
    pub near_in_boost: f32,
    /// Distance under which the attack of the shot button goes to its target, on the ground.
    pub rush: f32,
    /// The same distance in the air.
    pub rush_in_air: f32,
    /// The same distance during a boost.
    pub rush_in_boost: f32,
    /// Distance under which the special attack goes to its target, on the ground.
    pub special: f32,
    /// The same distance in the air.
    pub special_in_air: f32,
    /// The same distance during a boost.
    pub special_in_boost: f32,
}
