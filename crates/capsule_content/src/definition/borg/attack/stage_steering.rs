use serde::{Deserialize, Serialize};

/// How a unit turns to where the stick is held during a stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageSteering {
    /// Movement of the borg it turns as fast as.
    pub like: String,
    /// Times it turns in a tick.
    #[serde(default = "once")]
    pub times: u32,
}

const fn once() -> u32 {
    1
}
