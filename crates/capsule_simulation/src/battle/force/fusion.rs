use std::sync::Arc;

use capsule_content::definition::borg::FusionResult;

use crate::battle::BattleUnit;
use crate::unit::{UnitId, UnitProfile};

/// Two units of a team that become one borg, or that are one.
#[derive(Debug, Clone)]
pub(in crate::battle) struct Fusion {
    /// The unit whose borg leads, then the other one.
    pub(in crate::battle) members: [FusionMember; 2],
    /// What they become.
    pub(in crate::battle) result: FusionResult,
    /// Position among the members of the one that moves the borg, once they are one.
    pub(in crate::battle) driver: Option<usize>,
}

impl Fusion {
    /// Puts the one that is a part of the other where that one is, once they are one.
    pub(in crate::battle) fn seat_rider(&self, units: &mut [BattleUnit]) {
        let Some(driver) = self.driver else { return };
        let crew = [driver, 1 - driver].map(|place| self.members[place].unit);
        if let Ok([driver, rider]) = units.get_disjoint_mut(crew) {
            rider.ride(driver);
        }
    }

    /// The unit another one is a part of, once they are one.
    pub(in crate::battle) fn carrier(&self, unit: UnitId) -> Option<UnitId> {
        let driver = self.members[self.driver?].unit;
        let is_member = self.members.iter().any(|member| member.unit == unit.0);
        (is_member && driver != unit.0).then_some(UnitId(driver))
    }
}

/// One of the two units, as it was before it met the other one.
#[derive(Debug, Clone)]
pub(in crate::battle) struct FusionMember {
    /// Position among the units of the battle.
    pub(in crate::battle) unit: usize,
    /// Its borg.
    pub(in crate::battle) profile: Arc<UnitProfile>,
    /// Its colour.
    pub(in crate::battle) colour: String,
    /// Its level.
    pub(in crate::battle) level: i32,
}
