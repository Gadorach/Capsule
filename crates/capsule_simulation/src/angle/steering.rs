use glam::{Quat, Vec3};

/// A direction once turned to another one by at most `limit` degrees, level when they are opposite.
pub(crate) fn turned_to(from: Vec3, to: Vec3, limit: f32) -> Vec3 {
    let Some(to) = to.try_normalize() else {
        return from;
    };
    let angle = libm::acosf(from.dot(to).clamp(-1.0, 1.0));
    let limit = limit.to_radians();
    if angle <= limit {
        return to;
    }
    let axis = from.cross(to).try_normalize().unwrap_or(Vec3::Y);
    (Quat::from_axis_angle(axis, limit) * from).normalize_or(from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direction_turns_by_a_limited_angle() {
        let turned = turned_to(Vec3::Z, Vec3::X * 40.0, 30.0);
        assert!(
            (turned.angle_between(Vec3::Z).to_degrees() - 30.0).abs() < 0.01,
            "{turned}"
        );
        assert!(turned.x > 0.0);
        assert_eq!(turned_to(Vec3::Z, Vec3::X * 40.0, 95.0), Vec3::X);
        assert_eq!(turned_to(Vec3::Z, Vec3::ZERO, 30.0), Vec3::Z);
    }

    #[test]
    fn a_level_direction_turns_back_without_leaving_the_ground() {
        let turned = turned_to(Vec3::Z, Vec3::NEG_Z, 30.0);
        assert!(
            (turned.angle_between(Vec3::Z).to_degrees() - 30.0).abs() < 0.01,
            "{turned}"
        );
        assert_eq!(turned.y, 0.0);
    }
}
