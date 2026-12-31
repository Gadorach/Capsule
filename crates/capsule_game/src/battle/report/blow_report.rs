use capsule_simulation::battle::LastBlow;
use capsule_simulation::unit::UnitId;
use serde::Serialize;

/// What has beaten a team, by the positions of the units in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct BlowReport {
    /// The last unit the team has lost.
    pub victim: usize,
    /// The unit that has hit it last.
    pub striker: Option<usize>,
}

impl From<LastBlow> for BlowReport {
    fn from(blow: LastBlow) -> Self {
        Self {
            victim: blow.victim.index(),
            striker: blow.striker.map(UnitId::index),
        }
    }
}
