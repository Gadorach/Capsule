use super::{BattleUnit, Projectile};
use crate::unit::{Struck, Target, UnitId};

/// What a unit can choose its target among.
pub(super) struct TargetChoice<'a> {
    pub(super) unit: &'a BattleUnit,
    units: &'a [BattleUnit],
    projectiles: &'a [Projectile],
}

impl<'a> TargetChoice<'a> {
    pub(super) const fn new(
        unit: &'a BattleUnit,
        units: &'a [BattleUnit],
        projectiles: &'a [Projectile],
    ) -> Self {
        Self {
            unit,
            units,
            projectiles,
        }
    }

    /// The others that can be chosen: the allies, or the enemies and after them what these have shot.
    pub(super) fn others(&self, are_allies: bool) -> Vec<Struck> {
        let units = (0..self.units.len()).map(|index| Struck::Unit(UnitId(index)));
        let units = units.filter(|&other| self.can_be_chosen(other));
        let things = self.projectiles.iter().filter(|_| !are_allies);
        let things = things.filter(|thing| thing.aimable().is_some());
        let things = things.map(|thing| Struck::Thing(thing.number));
        units
            .chain(things)
            .filter(|&other| self.is_ally(other) == are_allies)
            .collect()
    }

    /// The enemies, and what they have shot, that a unit goes through when it asks for another one.
    pub(super) fn enemies(&self) -> Vec<Struck> {
        let mut enemies = self.others(false);
        enemies.retain(|&enemy| match enemy {
            Struck::Thing(number) => self.thing(number).is_some_and(|thing| !thing.is_passed_over()),
            Struck::Unit(_) | Struck::Obstacle(_) | Struck::Decor(_) => true,
        });
        enemies
    }

    /// The nearest one that can be chosen.
    pub(super) fn nearest(&self, is_ally: bool) -> Option<Struck> {
        let distance = |other: &Struck| self.distance_squared(*other);
        // The last one wins between two that are as near.
        let others = self.others(is_ally).into_iter().rev();
        others.min_by(|first, second| distance(first).total_cmp(&distance(second)))
    }

    pub(super) fn is_ally(&self, other: Struck) -> bool {
        let team = self.unit.state().team;
        self.team_of(other) == Some(team)
    }

    /// Whether something is still in the battle, a unit being there even defeated.
    pub(super) fn is_there(&self, other: Struck) -> bool {
        match other {
            Struck::Unit(id) => self.units.get(id.0).is_some_and(|other| !other.state().is_gone),
            Struck::Thing(_) | Struck::Obstacle(_) | Struck::Decor(_) => self.can_be_chosen(other),
        }
    }

    /// Whether something can still be reached.
    pub(super) fn can_be_chosen(&self, other: Struck) -> bool {
        match other {
            Struck::Unit(id) => self
                .units
                .get(id.0)
                .is_some_and(|other| other.can_be_aimed_at() && !std::ptr::eq(other, self.unit)),
            Struck::Thing(number) => self.thing(number).is_some_and(|thing| thing.aimable().is_some()),
            Struck::Obstacle(_) | Struck::Decor(_) => false,
        }
    }

    /// Something as the unit sees it when it aims at it.
    pub(super) fn target(&self, aimed: Struck) -> Option<Target> {
        let aimable = match aimed {
            Struck::Unit(id) => self.units.get(id.0)?.aimable(id),
            Struck::Thing(number) => self.thing(number)?.aimable()?,
            Struck::Obstacle(_) | Struck::Decor(_) => return None,
        };
        Some(aimable.seen_from(self.unit.aim_origin(), self.is_ally(aimed)))
    }

    fn thing(&self, number: u64) -> Option<&Projectile> {
        let mut things = self.projectiles.iter();
        things.find(|thing| thing.number == number)
    }

    fn team_of(&self, other: Struck) -> Option<usize> {
        match other {
            Struck::Unit(id) => Some(self.units.get(id.0)?.state().team),
            Struck::Thing(number) => Some(self.thing(number)?.team()),
            Struck::Obstacle(_) | Struck::Decor(_) => None,
        }
    }

    /// Square of the distance to the nearest part of something that can be aimed at.
    fn distance_squared(&self, other: Struck) -> f32 {
        let origin = self.unit.aim_origin();
        let distance = match other {
            Struck::Unit(id) => self
                .units
                .get(id.0)
                .map(|other| other.target_distance_squared(origin)),
            Struck::Thing(number) => self
                .thing(number)
                .and_then(Projectile::aimable)
                .map(|thing| thing.centre.distance_squared(origin)),
            Struck::Obstacle(_) | Struck::Decor(_) => None,
        };
        distance.unwrap_or(f32::INFINITY)
    }
}
