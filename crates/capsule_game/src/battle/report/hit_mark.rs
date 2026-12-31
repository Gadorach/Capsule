use capsule_simulation::unit::HitReport;
use serde::Serialize;

/// A hit of the last tick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HitMark {
    /// Position in the list of the unit that strikes.
    pub attacker: usize,
    /// Position in the list of the unit that is hit.
    pub victim: usize,
    /// Whether both are in the same team.
    pub is_ally: bool,
}

impl HitMark {
    /// The mark of a hit, unless it is on something else than a unit or does not count.
    pub fn of(hit: &HitReport) -> Option<Self> {
        hit.counts().then_some(())?;
        Some(Self {
            attacker: hit.attacker.index(),
            victim: hit.victim?.index(),
            is_ally: hit.is_ally,
        })
    }
}
