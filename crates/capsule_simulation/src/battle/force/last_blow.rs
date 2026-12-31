use crate::unit::UnitId;

/// What has beaten a team.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LastBlow {
    /// The last unit the team has lost.
    pub victim: UnitId,
    /// The unit that has hit it last.
    pub striker: Option<UnitId>,
}
