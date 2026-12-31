use capsule_simulation::battle::TeamState;
use serde::Serialize;

/// What is left to a team.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TeamReport {
    /// Energy left.
    pub energy: f32,
    /// Energy it started with.
    pub full_energy: f32,
    /// Whether the team loses once it has no energy left.
    pub has_energy: bool,
    /// Marked units it can still lose, or nothing when they do not count.
    pub marked_left: Option<u32>,
    /// What it has gathered to burst.
    pub burst: BurstReport,
}

/// What a team has gathered to burst.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct BurstReport {
    /// What it has gathered; it goes away during the burst.
    pub gathered: f32,
    /// What it must gather.
    pub full: f32,
    /// What it has gathered since the battle has begun.
    pub total: f32,
}

impl From<&TeamState> for TeamReport {
    fn from(state: &TeamState) -> Self {
        Self {
            energy: state.energy,
            full_energy: state.full_energy,
            has_energy: state.has_energy,
            marked_left: state.marked_left,
            burst: BurstReport {
                gathered: state.burst.gathered,
                full: state.burst.full,
                total: state.burst.total,
            },
        }
    }
}
