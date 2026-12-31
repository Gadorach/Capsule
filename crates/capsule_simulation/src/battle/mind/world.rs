use std::sync::Arc;

use glam::Vec3;
use rhai::{Array, Dynamic, Engine, FLOAT, INT};

use super::scene::Scene;
use super::seen_shot::SeenShot;
use super::seen_thing::SeenThing;
use super::seen_unit::SeenUnit;
use crate::arena::Arena;
use crate::script::{Stage, register_crossing};
use crate::unit::UnitId;

/// The battle around a unit, as its mind sees it.
#[derive(Debug, Clone)]
pub(super) struct World(pub(super) Arc<Scene>);

impl World {
    fn arena(&self) -> &Arena {
        &self.0.arena
    }

    fn stage(&self) -> Stage {
        Stage::new(Arc::clone(&self.0.arena))
    }

    /// The unit with an identifier, or nothing once it has left.
    fn unit(&mut self, id: INT) -> Dynamic {
        let index = usize::try_from(id).ok();
        let unit = index.and_then(|index| Some((index, self.0.units.get(index)?)));
        unit.filter(|(_, unit)| !unit.state().is_gone)
            .map_or(Dynamic::UNIT, |(index, _)| {
                Dynamic::from(SeenUnit::new(&self.0, UnitId(index)))
            })
    }

    /// Whether a player leads some of the units of a team, even while they are away.
    fn has_player(&mut self, team: INT) -> bool {
        let mut units = self.0.units.iter();
        units.any(|unit| usize::try_from(team) == Ok(unit.state().team) && unit.spawn().mind.is_none())
    }

    /// The highest thing that stands on the stage between a place and `reach` above it, or the height of the place.
    fn top_over(&mut self, place: Vec3, reach: FLOAT) -> FLOAT {
        let platform = self.arena().platform_below(place.x, place.z, place.y + reach);
        platform.map_or(place.y, |height| height.max(place.y))
    }

    /// Whether something that stands on the stage is between two places.
    fn has_obstacle_between(&mut self, from: Vec3, to: Vec3) -> bool {
        self.arena().has_solid_between(from, to)
    }

    /// Whether one of `count` lines goes through a wall or an obstacle, each one being `rise` above the last.
    fn has_wall_over(&mut self, from: Vec3, to: Vec3, rise: FLOAT, count: INT) -> bool {
        let arena = self.arena();
        (0..count).any(|line| {
            let height = Vec3::Y * rise * line as FLOAT;
            let (from, to) = (from + height, to + height);
            let is_inside = arena.is_inside(from) && arena.is_inside(to);
            is_inside && arena.wall_between(from, to).is_some() || arena.has_solid_between(from, to)
        })
    }

    /// Lets the scripts read the battle.
    pub(super) fn register(engine: &mut Engine) {
        engine
            .register_type_with_name::<Self>("World")
            .register_get("units", |world: &mut Self| -> Array {
                SeenUnit::all(&world.0).map(Dynamic::from).collect()
            })
            .register_fn("unit", Self::unit)
            .register_fn("has_player", Self::has_player)
            .register_get("shots", |world: &mut Self| -> Array {
                SeenShot::all(&world.0).map(Dynamic::from).collect()
            })
            .register_get("things", |world: &mut Self| -> Array {
                SeenThing::all(&world.0).map(Dynamic::from).collect()
            })
            .register_get("top", |world: &mut Self| world.arena().top())
            .register_fn("floor", |world: &mut Self, place: Vec3, step: FLOAT| {
                world.stage().floor(place, step)
            })
            .register_fn("ceiling", |world: &mut Self, place: Vec3, bottom: FLOAT| {
                world.stage().ceiling(place, bottom)
            })
            .register_fn("crossing", |world: &mut Self, from: Vec3, to: Vec3| {
                world.stage().crossing(from, to)
            })
            .register_fn("wall_between", |world: &mut Self, from: Vec3, to: Vec3| {
                world.stage().wall_between(from, to)
            })
            .register_fn("has_wall_over", Self::has_wall_over)
            .register_fn("top_over", Self::top_over)
            .register_fn("has_obstacle_between", Self::has_obstacle_between)
            .register_fn("is_inside", |world: &mut Self, place: Vec3| {
                world.arena().is_inside(place)
            })
            .register_fn("inside", |world: &mut Self, place: Vec3| {
                world.arena().inside(place)
            });
        register_crossing(engine);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::mind::test_scene::two_floors;

    #[test]
    fn several_lines_find_a_wall_the_first_one_goes_under() {
        let mut world = World(two_floors());
        let (from, to) = (Vec3::Y * 30.0, Vec3::new(450.0, 30.0, 0.0));
        assert!(!world.has_wall_over(from, to, 40.0, 2));
        assert!(world.has_wall_over(from, to, 40.0, 3));
        assert!(world.has_wall_over(to, from, 40.0, 3));
    }

    #[test]
    fn a_unit_nobody_knows_is_nothing() {
        let mut world = World(two_floors());
        assert!(world.unit(0).is_unit());
        assert!(world.unit(-1).is_unit());
    }
}
