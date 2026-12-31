use capsule_content::definition::borg::combat::LobDefinition;
use glam::{Vec3, Vec3Swizzles};

/// The movement of a projectile that falls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Lob {
    /// Distance covered in a tick.
    pub(super) velocity: Vec3,
    /// What each tick takes from its vertical speed.
    gravity: f32,
}

impl Lob {
    /// A projectile that leaves.
    pub(super) const fn new(definition: &LobDefinition, velocity: Vec3) -> Self {
        Self {
            velocity,
            gravity: definition.gravity,
        }
    }

    /// Changes its gravity to come down on a place, `way` going from the projectile to it.
    pub(super) fn reach(&mut self, definition: &LobDefinition, way: Vec3) {
        let ticks = way.xz().length() / self.velocity.xz().length();
        let wanted = 2.0 * (ticks * self.velocity.y - way.y) / (ticks * ticks);
        // Nothing can be found under the projectile itself.
        let wanted = if wanted >= definition.least_gravity {
            wanted.min(definition.greatest_gravity)
        } else {
            definition.least_gravity
        };
        let change = wanted - self.gravity;
        self.gravity += change.clamp(-definition.gravity_step, definition.gravity_step);
    }

    /// What each tick takes from its vertical speed.
    pub(super) const fn gravity(&self) -> f32 {
        self.gravity
    }

    /// Adds to its gravity.
    pub(super) fn hasten(&mut self, gain: f32) {
        self.gravity += gain;
    }

    /// Makes it fall slower or faster.
    pub(super) fn weigh(&mut self, share: f32) {
        self.gravity *= share;
    }

    /// Falls for one tick, and gives the height it gains.
    ///
    /// The projectile keeps its `speed` along the way it goes in.
    pub(super) fn fall(&mut self, speed: f32) -> f32 {
        let rise = self.velocity.y - self.gravity / 2.0;
        self.velocity.y -= self.gravity;
        let share = speed / self.velocity.length();
        if share.is_finite() {
            self.velocity.x *= share;
            self.velocity.z *= share;
        }
        rise
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::angle::lob_angle;

    const DEFINITION: LobDefinition = LobDefinition {
        gravity: 0.3,
        greatest_angle: 45.0,
        least_gravity: 0.0,
        greatest_gravity: 5.0,
        gravity_step: 5.0,
        unaimed_gain: 0.0,
        raising: None,
    };

    /// Height a projectile has once it is at the distance of a place.
    fn height_at(mut lob: Lob, distance: f32) -> f32 {
        let mut place = Vec3::ZERO;
        while place.z < distance {
            let level = lob.velocity.z;
            place.y += lob.velocity.y - lob.gravity / 2.0;
            lob.velocity.y -= lob.gravity;
            place.z += level;
        }
        place.y
    }

    #[test]
    fn the_angle_brings_it_to_its_target() {
        let way = Vec3::new(0.0, 100.0, 1200.0);
        let angle = lob_angle(&DEFINITION, 60.0, way);
        let velocity = Vec3::new(0.0, libm::sinf(angle), libm::cosf(angle)) * 60.0;
        let height = height_at(Lob::new(&DEFINITION, velocity), way.z);
        assert!((height - way.y).abs() < 15.0, "{height}");
    }

    #[test]
    fn the_gravity_brings_it_to_its_target() {
        let way = Vec3::new(0.0, -300.0, 900.0);
        let mut lob = Lob::new(&DEFINITION, Vec3::new(0.0, 10.0, 60.0));
        lob.reach(&DEFINITION, way);
        let height = height_at(lob, way.z);
        assert!((height - way.y).abs() < 1.0, "{height}");
    }

    #[test]
    fn the_gravity_changes_little_by_little() {
        let definition = LobDefinition {
            gravity_step: 0.1,
            ..DEFINITION
        };
        let mut lob = Lob::new(&definition, Vec3::Z * 60.0);
        lob.reach(&definition, Vec3::new(0.0, -900.0, 60.0));
        assert!((lob.gravity - 0.4).abs() < 0.0001, "{}", lob.gravity);
    }

    #[test]
    fn what_hastens_it_adds_to_its_gravity() {
        let mut lob = Lob::new(&DEFINITION, Vec3::Z * 60.0);
        lob.hasten(0.05);
        lob.hasten(0.05);
        assert!((lob.gravity() - 0.4).abs() < 0.0001, "{}", lob.gravity());
    }

    #[test]
    fn a_fall_keeps_the_speed() {
        let mut lob = Lob::new(&DEFINITION, Vec3::new(0.0, 40.0, 30.0));
        for _ in 0..200 {
            lob.fall(50.0);
        }
        assert!(lob.velocity.y < -19.0);
        assert!(lob.velocity.z < 47.0, "{}", lob.velocity);
    }
}
