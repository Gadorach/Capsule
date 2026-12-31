use serde::{Deserialize, Serialize};

/// What the unit shoots again and again while a stage goes on, besides what it shoots as the stage starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageVolley {
    /// Names of the projectiles that leave together, for each time in turn.
    pub shots: Vec<Vec<String>>,
    /// Ticks from one time to the next.
    pub period: u32,
    /// Weapon the sequence has to give before the first ones leave, if they wait for one.
    #[serde(default)]
    pub weapon: Option<i64>,
    /// Whether the first ones leave again after the last ones.
    #[serde(default)]
    pub repeats: bool,
}
