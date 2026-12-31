use serde::{Deserialize, Serialize};

/// What ends a battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BattleEnding {
    /// Ticks the battle lasts, or nothing when it has no end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<u32>,
    /// Who wins when the time is over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_out: Option<TimeOut>,
}

/// Who wins when the time is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeOut {
    /// The first team.
    Win,
    /// The others.
    Lose,
    /// Nobody.
    Draw,
}
