use capsule_content::definition::borg::combat::LobDefinition;
use glam::{Vec3, Vec3Swizzles};

/// Smallest distance along the ground that an angle can be found for.
const SHORTEST_DISTANCE: f32 = 0.0001;

/// Angle something that falls leaves at to come down on a place, in radians above the ground.
///
/// `way` goes from it to the place, and `speed` is its first one.
/// Beyond the places it can reach, the angle comes down again with the distance.
pub(crate) fn lob_angle(lob: &LobDefinition, speed: f32, way: Vec3) -> f32 {
    let distance = way.xz().length().max(SHORTEST_DISTANCE);
    let drop = lob.gravity * distance * distance / (2.0 * speed * speed);
    let left = distance * distance - 4.0 * drop * (drop + way.y);
    let angle = libm::atanf((distance - left.max(0.0).sqrt()) / (2.0 * drop));
    angle.min(lob.greatest_angle.to_radians())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOB: LobDefinition = LobDefinition {
        gravity: 0.3,
        greatest_angle: 40.0,
        least_gravity: 0.0,
        greatest_gravity: 5.0,
        gravity_step: 5.0,
        unaimed_gain: 0.0,
        raising: None,
    };
    const SPEED: f32 = 60.0;

    #[test]
    fn it_comes_down_on_the_place() {
        let way = Vec3::new(0.0, 100.0, 1200.0);
        let angle = lob_angle(&LOB, SPEED, way);
        let ticks = way.z / (SPEED * libm::cosf(angle));
        let height = ticks * SPEED * libm::sinf(angle) - LOB.gravity * ticks * ticks / 2.0;
        assert!((height - way.y).abs() < 0.1, "{height}");
    }

    #[test]
    fn a_far_place_does_not_raise_it_beyond_its_greatest_angle() {
        let farthest = SPEED * SPEED / LOB.gravity;
        let angle = lob_angle(&LOB, SPEED, Vec3::Z * farthest);
        assert!((angle.to_degrees() - LOB.greatest_angle).abs() < 0.001, "{angle}");
    }

    #[test]
    fn a_place_out_of_reach_lowers_it_again() {
        let farthest = SPEED * SPEED / LOB.gravity;
        let angle = lob_angle(&LOB, SPEED, Vec3::Z * farthest * 2.0);
        assert!((libm::tanf(angle) - 0.5).abs() < 0.001, "{angle}");
    }
}
