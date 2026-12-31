use std::sync::Arc;

use glam::Vec3;
use rhai::{Dynamic, Engine, FLOAT, ImmutableString};

use super::given_number::{Checked, given_number};
use crate::arena::{Arena, Crossing, Obstruction, Surface};

/// The stage, as the scripts see it.
#[derive(Debug, Clone)]
pub(crate) struct Stage(Arc<Arena>);

impl Stage {
    pub(crate) const fn new(arena: Arc<Arena>) -> Self {
        Self(arena)
    }

    /// The highest floor a body can stand on around a place: it is at most `step` above it, and under the ceiling.
    ///
    /// Without any, it is the lowest floor above.
    pub(crate) fn floor(&self, place: Vec3, step: FLOAT) -> FLOAT {
        let arena = &self.0;
        if !arena.is_inside(place) {
            return place.y;
        }
        let ceiling = arena.ceiling_at(place.x, place.z, place.y);
        let top = (place.y + step).min(ceiling);
        arena.floor_at(place.x, place.z, top).height
    }

    /// The lowest ceiling above the height `bottom`.
    pub(crate) fn ceiling(&self, place: Vec3, bottom: FLOAT) -> FLOAT {
        let arena = &self.0;
        if arena.is_inside(place) {
            arena.ceiling_at(place.x, place.z, bottom)
        } else {
            place.y
        }
    }

    /// The first part of the stage a straight line goes through, if both ends are inside the limits.
    pub(crate) fn crossing(&self, from: Vec3, to: Vec3) -> Dynamic {
        let arena = &self.0;
        let is_inside = arena.is_inside(from) && arena.is_inside(to);
        let crossing = is_inside.then(|| arena.crossing(from, to));
        crossing.flatten().map_or(Dynamic::UNIT, Dynamic::from)
    }

    /// The end of a straight line, cut where it leaves the limits.
    pub(crate) fn cut(&self, from: Vec3, to: Vec3) -> Vec3 {
        self.0.cut(from, to)
    }

    /// The first wall a straight line goes through, if both ends are inside the limits.
    pub(crate) fn wall_between(&self, from: Vec3, to: Vec3) -> Dynamic {
        let arena = &self.0;
        let is_inside = arena.is_inside(from) && arena.is_inside(to);
        let wall = is_inside.then(|| arena.wall_between(from, to));
        wall.flatten().map_or(Dynamic::UNIT, Dynamic::from)
    }

    /// Whether what is shot is lost at a place.
    pub(crate) fn is_outside(&self, place: Vec3) -> bool {
        self.0.obstruction(place, place) == Some(Obstruction::Limits)
    }

    /// The nearest place inside the limits.
    pub(crate) fn inside(&self, place: Vec3) -> Vec3 {
        self.0.inside(place)
    }

    /// The height nothing goes above.
    pub(crate) fn top(&self) -> FLOAT {
        self.0.top()
    }

    /// Lets the scripts read the stage.
    pub(crate) fn register(engine: &mut Engine) {
        engine
            .register_type_with_name::<Self>("Stage")
            .register_get("top", |stage: &mut Self| stage.top())
            .register_fn(
                "floor",
                |stage: &mut Self, place: Vec3, step: Dynamic| -> Checked<FLOAT> {
                    Ok(stage.floor(place, given_number(&step)?))
                },
            )
            .register_fn(
                "ceiling",
                |stage: &mut Self, place: Vec3, bottom: Dynamic| -> Checked<FLOAT> {
                    Ok(stage.ceiling(place, given_number(&bottom)?))
                },
            )
            .register_fn("crossing", |stage: &mut Self, from: Vec3, to: Vec3| {
                stage.crossing(from, to)
            })
            .register_fn("cut", |stage: &mut Self, from: Vec3, to: Vec3| {
                stage.cut(from, to)
            })
            .register_fn("wall_between", |stage: &mut Self, from: Vec3, to: Vec3| {
                stage.wall_between(from, to)
            })
            .register_fn("inside", |stage: &mut Self, place: Vec3| stage.inside(place))
            .register_fn("is_outside", |stage: &mut Self, place: Vec3| {
                stage.is_outside(place)
            });
        register_crossing(engine);
    }
}

/// Lets the scripts read where a line goes through the stage.
pub(crate) fn register_crossing(engine: &mut Engine) {
    engine
        .register_type_with_name::<Crossing>("Crossing")
        .register_get("place", |crossing: &mut Crossing| crossing.place)
        .register_get("normal", |crossing: &mut Crossing| crossing.normal)
        .register_get("surface", |crossing: &mut Crossing| -> ImmutableString {
            match crossing.surface {
                Surface::Floor => "floor",
                Surface::Wall => "wall",
                Surface::Ceiling => "ceiling",
            }
            .into()
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::test_arena::two_floors;

    fn stage() -> Stage {
        Stage::new(Arc::new(two_floors()))
    }

    #[test]
    fn the_floor_is_the_highest_one_a_step_reaches() {
        let (stage, place) = (stage(), Vec3::Y * 60.0);
        assert_eq!(stage.floor(place, 0.0), 0.0);
        assert_eq!(stage.floor(place, 40.0), 100.0);
        assert_eq!(stage.ceiling(place, 60.0), 300.0);
        assert_eq!(stage.top(), 300.0);
    }

    #[test]
    fn nothing_is_known_outside_the_limits() {
        let stage = stage();
        let outside = Vec3::new(900.0, 60.0, 0.0);
        assert_eq!(stage.floor(outside, 0.0), outside.y);
        assert_eq!(stage.ceiling(outside, 0.0), outside.y);
        let below = Vec3::new(900.0, -60.0, 0.0);
        assert!(stage.crossing(outside, below).is_unit());
    }

    #[test]
    fn a_line_tells_what_it_goes_through() {
        let stage = stage();
        let (above, below) = (Vec3::Y * 60.0, Vec3::Y * -60.0);
        let crossing = stage.crossing(above, below).try_cast::<Crossing>();
        let floor = Crossing {
            surface: Surface::Floor,
            place: Vec3::ZERO,
            normal: Vec3::Y,
        };
        assert_eq!(crossing, Some(floor));
        assert!(stage.wall_between(above, below).is_unit());
    }

    #[test]
    fn what_is_shot_is_lost_a_little_beyond_the_limits() {
        let stage = stage();
        assert!(!stage.is_outside(Vec3::new(540.0, -190.0, 0.0)));
        assert!(stage.is_outside(Vec3::new(560.0, 0.0, 0.0)));
        assert!(stage.is_outside(Vec3::Y * -210.0));
        assert!(!stage.is_outside(Vec3::Y * 340.0) && stage.is_outside(Vec3::Y * 360.0));
    }
}
