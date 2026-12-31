use capsule_content::definition::battle::{Facing, FacingTarget, NamedPlace, Place, StartPlan};
use capsule_content::definition::{ForceDefinition, ReturnClearing};
use fastrand::Rng;
use glam::{Vec2, Vec3, Vec3Swizzles};

use super::{StartPlace, UnitSlot, UnitSpawn};
use crate::angle::Heading;
use crate::arena::Arena;
use crate::battle::BattleUnit;

const FULL_TURN: f32 = 360.0;

/// Finds where the units come.
pub(in crate::battle) struct Arrival<'a> {
    pub(in crate::battle) arena: &'a Arena,
    pub(in crate::battle) force: &'a ForceDefinition,
    pub(in crate::battle) units: &'a [BattleUnit],
    pub(in crate::battle) slots: &'a [UnitSlot],
    pub(in crate::battle) chance: &'a mut Rng,
}

impl Arrival<'_> {
    /// Where the first borg of someone comes and what it looks at, `rank` being its own in its team.
    pub(in crate::battle) fn first(
        &mut self,
        spawn: &UnitSpawn,
        plan: &StartPlan,
        rank: usize,
    ) -> StartPlace {
        let height = spawn.profile.borg.start_height;
        let given = self.given_place(spawn, rank).filter(|_| plan.keeps_to_stage);
        let position = match (given, plan.place) {
            (Some(given), _) => given,
            (None, Place::At(place)) => self.standing(Vec3::from_array(place), height),
            (None, Place::Named(NamedPlace::NearAlly)) => {
                let place = self.near_ally(spawn, None);
                self.on_floor(place) + Vec3::Y * height
            }
        };
        self.facing(position, spawn, plan.facing)
    }

    /// Where a unit of a wave comes and what it looks at.
    pub(in crate::battle) fn wave(&mut self, spawn: &UnitSpawn, plan: &StartPlan) -> StartPlace {
        let position = match plan.place {
            Place::At(place) => self.standing(Vec3::from_array(place), 0.0),
            Place::Named(NamedPlace::NearAlly) => {
                let place = self.near_ally(spawn, None);
                let floor = self.on_floor(place);
                if plan.height == 0.0 {
                    floor
                } else if floor.y <= plan.height {
                    floor.with_y(plan.height)
                } else {
                    floor + Vec3::Y * self.force.raised_height
                }
            }
        };
        self.facing(position, spawn, plan.facing)
    }

    /// Where the next borg of a slot comes, after another one.
    pub(in crate::battle) fn next(&mut self, spawn: &UnitSpawn, slot: usize) -> StartPlace {
        let given = self.given_place(spawn, self.slots[slot].rank);
        let position = given.unwrap_or_else(|| {
            let place = self.near_ally(spawn, Some(slot));
            self.on_floor(place) + Vec3::Y * spawn.profile.borg.start_height
        });
        self.facing(position, spawn, Facing::Towards(FacingTarget::Centre))
    }

    /// The place the stage has for the borgs that only come back at given places.
    fn given_place(&self, spawn: &UnitSpawn, rank: usize) -> Option<Vec3> {
        let places = self.arena.returns().places.get(spawn.team)?;
        let place = Vec3::from_array(places[rank.checked_rem(places.len())?]);
        let is_given = spawn.profile.borg.returns_at_places;
        is_given.then(|| self.above_floor(place))
    }

    /// A place of a plan, a height of 0 meaning at some height above the floor.
    fn standing(&self, place: Vec3, height: f32) -> Vec3 {
        if place.y == 0.0 {
            self.on_floor(place) + Vec3::Y * height
        } else {
            self.above_floor(place)
        }
    }

    fn above_floor(&self, place: Vec3) -> Vec3 {
        let floor = self.on_floor(place);
        floor.with_y(place.y.max(floor.y))
    }

    fn on_floor(&self, place: Vec3) -> Vec3 {
        let inside = self.arena.inside(place);
        inside.with_y(self.arena.ground_at(inside.x, inside.z, f32::MAX).height)
    }

    /// A place around the unit of the team that has the fewest hit points left, even when its next borg is awaited.
    fn near_ally(&mut self, spawn: &UnitSpawn, slot: Option<usize>) -> Vec3 {
        let allies = self.units.iter().zip(self.slots).enumerate();
        let allies = allies.filter(|(index, (unit, ally))| {
            let state = unit.state();
            Some(*index) != slot && state.team == spawn.team && (!state.is_gone || ally.is_taken())
        });
        // The last one of those that have as many left.
        let weakest = allies
            .map(|(_, (unit, _))| unit.state())
            .rev()
            .min_by(|first, second| first.health.total_cmp(&second.health));
        let (centre, distance) = weakest.map_or((Vec2::ZERO, self.force.lone_return_distance), |ally| {
            (ally.position.xz(), spawn.profile.borg.return_distance)
        });
        let directions = self.force.return_directions.max(1);
        let turn = self.chance.u32(0..directions) as f32 / directions as f32;
        let place = centre + Heading::from_degrees(turn * FULL_TURN).vector().xz() * distance;
        let place = match self.arena.returns().clearing {
            Some(clearing) => out_of(clearing, place, self.chance),
            None => place,
        };
        let place = self.arena.brought_back(place, self.force.return_margin);
        Vec3::new(place.x, 0.0, place.y)
    }

    /// Makes a unit look at something from its place.
    fn facing(&self, position: Vec3, spawn: &UnitSpawn, facing: Facing) -> StartPlace {
        StartPlace {
            position,
            facing: self.heading(position, spawn, facing),
        }
    }

    fn heading(&self, position: Vec3, spawn: &UnitSpawn, facing: Facing) -> Heading {
        let is_player = |unit: &&BattleUnit| unit.spawn().mind.is_none();
        let player = self.units.iter().find(is_player);
        let target = match facing {
            Facing::Angle(degrees) => return Heading::from_degrees(degrees),
            Facing::Towards(FacingTarget::Centre) => None,
            Facing::Towards(FacingTarget::Player) => player,
            Facing::Towards(FacingTarget::Ally) => {
                let team = player.map(|player| player.state().team);
                let mut others = self.units.iter().filter(|unit| !is_player(unit));
                others.find(|unit| Some(unit.state().team) == team)
            }
        };
        let target = target.map(|unit| unit.state().position);
        let ahead = target.unwrap_or(Vec3::ZERO) - position;
        if ahead.x == 0.0 && ahead.z == 0.0 {
            return spawn.facing;
        }
        Heading::of(Vec2::new(ahead.x, ahead.z))
    }
}

/// The nearest place outside of the room in the middle of the stage.
fn out_of(clearing: ReturnClearing, place: Vec2, chance: &mut Rng) -> Vec2 {
    if place.abs().max_element() <= clearing.middle {
        let mut aside = || clearing.refuge + chance.u32(0..clearing.refuge_spread.max(1)) as f32;
        return Vec2::new(aside(), aside());
    }
    place.clamp_length_min(clearing.radius)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEARING: ReturnClearing = ReturnClearing {
        radius: 100.0,
        middle: 10.0,
        refuge: 70.0,
        refuge_spread: 64,
    };

    #[test]
    fn nobody_comes_back_in_the_middle_of_some_stages() {
        let mut chance = Rng::with_seed(1);
        let mut out = |x: f32, z: f32| out_of(CLEARING, Vec2::new(x, z), &mut chance);
        assert_eq!(out(0.0, 200.0), Vec2::new(0.0, 200.0));
        assert!(out(30.0, 40.0).distance(Vec2::new(60.0, 80.0)) < 1e-3);
        let refuge = out(-10.0, 10.0);
        assert!(
            refuge.min_element() >= 70.0 && refuge.max_element() < 134.0,
            "{refuge}"
        );
    }
}
