use glam::Vec3;

use super::UnitState;
use crate::unit::Target;

/// Distance of the point a unit without target aims at.
const DISTANCE_WITHOUT_TARGET: f32 = 20_000.0;

impl UnitState {
    /// Aims at a target, or straight ahead at the height of `origin` without any.
    pub(crate) fn aim(&mut self, target: Option<Target>, origin: Vec3) {
        self.target = target;
        self.aim_origin = origin;
        self.aim_point = self.known_target().map_or_else(
            || (self.facing.vector() * DISTANCE_WITHOUT_TARGET).with_y(origin.y),
            |target| target.point,
        );
    }

    /// What its attacks go to: its target, unless it no longer knows where that one is.
    #[must_use]
    pub fn known_target(&self) -> Option<Target> {
        self.target.filter(|_| !self.is_aimless)
    }

    /// The way to the target from where the feet were as the tick began, or straight ahead without any.
    ///
    /// The unit knows how far its target is by this way.
    pub(crate) fn way_from_start(&self) -> Vec3 {
        self.known_target()
            .map_or_else(|| self.way_ahead(), |target| target.point - self.position)
    }

    /// The way from the feet to the target, or from the feet straight ahead without any.
    ///
    /// The unit turns to its target by this way.
    pub(crate) fn way_from_feet(&self) -> Vec3 {
        self.known_target().map_or_else(
            || self.way_ahead(),
            |target| target.point - self.position - self.clip_step - self.legs_step(),
        )
    }

    /// The way to the target from where what is left of the last movement takes the feet in this tick, or straight ahead
    /// without any.
    pub(crate) fn way_after_glide(&self) -> Vec3 {
        let way = self.way_from_feet();
        if self.acts_with_upper || self.known_target().is_none() {
            way
        } else {
            way - self.momentum * self.glide
        }
    }

    /// Where the legs take the unit in this tick, which the upper body acts after.
    fn legs_step(&self) -> Vec3 {
        if !self.acts_with_upper {
            return Vec3::ZERO;
        }
        self.heading.vector() * self.speed * self.tempo * self.stride + self.momentum * self.glide
    }

    /// The way from the part of its body that aims to the target, or straight ahead without any.
    ///
    /// The unit aims up or down and leaps by this way.
    pub(crate) fn way_from_aim(&self) -> Vec3 {
        self.known_target()
            .map_or_else(|| self.way_ahead(), |target| target.way())
    }

    /// The way from its hips to the target, or straight ahead without any.
    ///
    /// The unit tilts its body over its hips by this way.
    pub(crate) fn way_from_hips(&self) -> Vec3 {
        self.known_target()
            .map_or_else(|| self.way_ahead(), |target| target.point - self.hips)
    }

    fn way_ahead(&self) -> Vec3 {
        self.facing.vector() * DISTANCE_WITHOUT_TARGET
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit::{Struck, UnitId};

    #[test]
    fn the_way_after_a_glide_starts_from_where_the_last_movement_takes_the_feet() {
        const GLIDE: f32 = 0.5;
        let point = Vec3::new(0.0, 20.0, 100.0);
        let mut unit = UnitState {
            position: Vec3::X * 10.0,
            momentum: Vec3::new(8.0, 0.0, 4.0),
            glide: GLIDE,
            ..UnitState::default()
        };
        assert_eq!(unit.way_after_glide(), unit.way_from_feet());
        unit.target = Some(Target {
            what: Struck::Unit(UnitId::new(1)),
            unit: UnitId::new(1),
            point,
            origin: unit.position,
            is_ally: false,
            feet: point.with_y(0.0),
            height: 40.0,
        });
        assert_eq!(unit.way_from_feet(), Vec3::new(-10.0, 20.0, 100.0));
        assert_eq!(unit.way_after_glide(), Vec3::new(-14.0, 20.0, 98.0));
        unit.acts_with_upper = true;
        assert_eq!(unit.way_after_glide(), unit.way_from_feet());
    }
}
