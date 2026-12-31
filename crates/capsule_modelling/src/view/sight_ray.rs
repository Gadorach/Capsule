use glam::Vec3;
use parry3d::math::Vector;
use parry3d::query::Ray;
use parry3d::query::details::local_ray_intersection_with_triangle;

/// What is under a point of the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SightRay {
    /// Where it starts.
    pub origin: Vec3,
    /// Where it goes, with a length of 1.
    pub direction: Vec3,
}

impl SightRay {
    /// The place it goes through at a distance from its start.
    #[must_use]
    pub fn at(&self, distance: f32) -> Vec3 {
        self.origin + self.direction * distance
    }

    /// Distance to where it crosses a triangle, whichever side it comes from.
    #[must_use]
    pub fn triangle_distance(&self, corners: [Vec3; 3]) -> Option<f32> {
        let vector = |place: Vec3| Vector::from_array(place.to_array());
        let [first, second, third] = corners.map(vector);
        let ray = Ray::new(vector(self.origin), vector(self.direction));
        let (hit, _) = local_ray_intersection_with_triangle(first, second, third, &ray)?;
        Some(hit.time_of_impact)
    }

    /// Distance to where it crosses a plane, on either side of its start.
    #[must_use]
    pub fn plane_distance(&self, place: Vec3, normal: Vec3) -> Option<f32> {
        let approach = self.direction.dot(normal);
        let distance = (place - self.origin).dot(normal) / approach;
        distance.is_finite().then_some(distance)
    }

    /// The place of a line that is the closest to it.
    ///
    /// There is none when the line goes the same way as it.
    #[must_use]
    pub fn closest_on_line(&self, place: Vec3, direction: Vec3) -> Option<Vec3> {
        let across = self.direction.cross(direction);
        let length = across.length_squared();
        let along = (self.origin - place).cross(self.direction).dot(across) / -length;
        along.is_finite().then(|| place + direction * along)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAY: SightRay = SightRay {
        origin: Vec3::new(2.0, 3.0, 10.0),
        direction: Vec3::NEG_Z,
    };

    #[test]
    fn a_ray_crosses_a_plane_unless_it_goes_along_it() {
        assert_eq!(RAY.plane_distance(Vec3::ZERO, Vec3::Z), Some(10.0));
        assert_eq!(RAY.at(10.0), Vec3::new(2.0, 3.0, 0.0));
        assert_eq!(RAY.plane_distance(Vec3::ZERO, Vec3::X), None);
    }

    #[test]
    fn a_ray_crosses_a_triangle_from_both_sides() {
        let corners = [Vec3::ZERO, Vec3::X * 5.0, Vec3::Y * 9.0];
        assert_eq!(RAY.triangle_distance(corners), Some(10.0));
        let [first, second, third] = corners;
        assert_eq!(RAY.triangle_distance([first, third, second]), Some(10.0));
        assert_eq!(RAY.triangle_distance([first, second, Vec3::Y]), None);
    }

    #[test]
    fn the_closest_place_of_an_axis_is_the_one_under_the_ray() {
        let closest = RAY.closest_on_line(Vec3::ZERO, Vec3::X).expect("a place");
        assert!(closest.abs_diff_eq(Vec3::X * 2.0, 1e-5), "{closest}");
        let closest = RAY.closest_on_line(Vec3::ZERO, Vec3::Y * 4.0).expect("a place");
        assert!(closest.abs_diff_eq(Vec3::Y * 3.0, 1e-5), "{closest}");
        assert_eq!(RAY.closest_on_line(Vec3::ZERO, Vec3::Z), None);
    }
}
