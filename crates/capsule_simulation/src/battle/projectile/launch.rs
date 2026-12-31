use std::sync::Arc;

use glam::Affine3A;
use rhai::{ImmutableString, Map};

use crate::battle::BattleUnit;
use crate::unit::{ShotOrder, Target, UnitId, UnitProfile};

/// What a projectile leaves with.
#[derive(Debug, Clone)]
pub(in crate::battle) struct Launch<'a> {
    /// The unit that shoots it.
    pub(in crate::battle) owner: UnitId,
    pub(in crate::battle) unit: &'a BattleUnit,
    /// The borg it belongs to, which the unit may have left since.
    pub(in crate::battle) profile: &'a Arc<UnitProfile>,
    pub(in crate::battle) team: usize,
    /// Name of the projectile in the borg.
    pub(in crate::battle) name: ImmutableString,
    /// Place it leaves from, or nothing for its joint on the unit.
    pub(in crate::battle) place: Option<Affine3A>,
    /// Joint of the unit it stays on instead of its own, if any.
    pub(in crate::battle) joint: Option<usize>,
    /// What its size is multiplied by.
    pub(in crate::battle) size: f32,
    /// Ticks the unit asks it to wait for.
    pub(in crate::battle) delay: f32,
    /// Values only its behaviour reads, over those of its definition.
    pub(in crate::battle) extra: Map,
    /// What it is aimed at.
    pub(in crate::battle) target: Option<Target>,
    /// Its number among everything that has been shot, which decides its luck.
    pub(in crate::battle) number: u64,
}

impl<'a> Launch<'a> {
    /// Something a unit shoots by itself.
    pub(in crate::battle) fn by_unit(
        owner: UnitId,
        unit: &'a BattleUnit,
        order: ShotOrder,
        number: u64,
    ) -> Self {
        Self {
            owner,
            unit,
            profile: unit.profile(),
            team: unit.state().team,
            name: order.name,
            place: order.place.map(Affine3A::from_translation),
            joint: None,
            size: order.size,
            delay: order.delay,
            extra: Map::new(),
            target: unit.state().known_target(),
            number,
        }
    }
}
