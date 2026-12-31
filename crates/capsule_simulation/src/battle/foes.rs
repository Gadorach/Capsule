use std::collections::BTreeMap;
use std::sync::Arc;

use super::{BattleUnit, Projectile};
use crate::unit::{Aimable, UnitId};

/// Everything the units can aim at in a tick, by the team that aims at it.
#[derive(Debug, Default)]
pub(super) struct Foes(BTreeMap<usize, Arc<[Aimable]>>);

impl Foes {
    /// What the teams of the units can aim at, the units before what they have shot.
    pub(super) fn new(units: &[BattleUnit], projectiles: &[Projectile]) -> Self {
        let bodies = units
            .iter()
            .enumerate()
            .filter(|(_, unit)| unit.can_be_aimed_at())
            .map(|(index, unit)| (unit.state().team, unit.aimable(UnitId(index))));
        let things = projectiles.iter();
        let things = things.filter_map(|thing| Some((thing.team(), thing.aimable()?)));
        let aimables: Vec<(usize, Aimable)> = bodies.chain(things).collect();
        let teams = units.iter().map(|unit| unit.state().team);
        Self(
            teams
                .map(|team| {
                    let foes = aimables.iter().filter(|(other, _)| *other != team);
                    (team, foes.map(|&(_, foe)| foe).collect())
                })
                .collect(),
        )
    }

    /// What a team can aim at.
    pub(super) fn of_team(&self, team: usize) -> Arc<[Aimable]> {
        self.0.get(&team).cloned().unwrap_or_default()
    }
}
