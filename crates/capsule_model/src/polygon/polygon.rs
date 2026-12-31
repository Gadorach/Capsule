use glam::{Quat, Vec2, Vec3};

/// The places of the corners of a face, clockwise as seen from its front.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Polygon {
    /// The places.
    pub places: Vec<Vec3>,
}

impl Polygon {
    /// The area of the face, towards where it looks.
    ///
    /// It holds for a face that is not flat too, as its average.
    #[must_use]
    pub fn area_vector(&self) -> Vec3 {
        let Some(origin) = self.places.first().copied() else {
            return Vec3::ZERO;
        };
        let pairs = self.places.iter().zip(self.places.iter().skip(1));
        let doubled: Vec3 = pairs
            .map(|(first, second)| (*second - origin).cross(*first - origin))
            .sum();
        doubled / 2.0
    }

    /// Its area.
    #[must_use]
    pub fn area(&self) -> f32 {
        self.area_vector().length()
    }

    /// Where it looks, or nothing when it has no area.
    #[must_use]
    pub fn normal(&self) -> Vec3 {
        self.area_vector().normalize_or_zero()
    }

    /// The middle of its corners.
    #[must_use]
    pub fn centre(&self) -> Vec3 {
        let sum: Vec3 = self.places.iter().sum();
        sum / self.places.len().max(1) as f32
    }

    /// The angle of a corner, in radians.
    #[must_use]
    pub fn angle(&self, corner: usize) -> f32 {
        let count = self.places.len();
        let place = |position: usize| self.places.get(position.checked_rem(count)?).copied();
        let sides = (
            place((corner + count).saturating_sub(1)),
            place(corner),
            place(corner + 1),
        );
        let (Some(before), Some(middle), Some(after)) = sides else {
            return 0.0;
        };
        let (before, after) = (before - middle, after - middle);
        libm::atan2f(before.cross(after).length(), before.dot(after))
    }

    /// Its corners on a plane that faces it, clockwise ones being given counter-clockwise.
    #[must_use]
    pub fn flattened(&self) -> Vec<Vec2> {
        let turn = Quat::from_rotation_arc(self.normal().try_normalize().unwrap_or(Vec3::Z), Vec3::NEG_Z);
        let centre = self.centre();
        self.places
            .iter()
            .map(|place| (turn * (*place - centre)).truncate())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    /// A square of 2 by 2 seen from Z, clockwise.
    fn square() -> Polygon {
        Polygon {
            places: vec![Vec3::ZERO, Vec3::Y * 2.0, Vec3::new(2.0, 2.0, 0.0), Vec3::X * 2.0],
        }
    }

    #[test]
    fn a_clockwise_face_looks_at_who_sees_it_so() {
        assert_eq!(square().normal(), Vec3::Z);
        assert_eq!(square().area(), 4.0);
        assert_eq!(square().centre(), Vec3::new(1.0, 1.0, 0.0));
        assert!((square().angle(0) - FRAC_PI_2).abs() < 1e-6);
        assert!((square().angle(3) - FRAC_PI_2).abs() < 1e-6);
    }

    #[test]
    fn a_face_is_flattened_without_being_changed() {
        let turn = Quat::from_rotation_x(1.2);
        let polygon = Polygon {
            places: square().places.iter().map(|place| turn * *place).collect(),
        };
        let flat = polygon.flattened();
        assert!((flat[0].distance(flat[2]) - 8.0_f32.sqrt()).abs() < 1e-5);
        let turned = (flat[1] - flat[0]).perp_dot(flat[2] - flat[0]);
        assert!(turned > 0.0, "{turned}");
    }

    #[test]
    fn nothing_looks_nowhere() {
        assert_eq!(Polygon::default().normal(), Vec3::ZERO);
        assert_eq!(Polygon::default().angle(0), 0.0);
        assert!(Polygon::default().flattened().is_empty());
    }
}
