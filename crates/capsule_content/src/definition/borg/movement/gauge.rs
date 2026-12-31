use serde::{Deserialize, Serialize};

/// What quick moves and flying consume.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gauge {
    /// Amount when full.
    pub maximum: i32,
    /// Ticks on the ground before it fills again.
    pub refill_delay: i32,
    /// Amount regained each tick.
    pub refill: i32,
    /// Amount spent when an engine starts.
    pub jetpack_start_cost: i32,
    /// Amount spent each tick an engine runs.
    pub jetpack_tick_cost: i32,
    /// Amount spent when a quick move starts.
    pub boost_start_cost: i32,
    /// Amount spent each tick of a quick move.
    pub boost_tick_cost: i32,
    /// Whether it also fills again in the air, when the borg does not boost.
    #[serde(default)]
    pub refills_in_air: bool,
}
