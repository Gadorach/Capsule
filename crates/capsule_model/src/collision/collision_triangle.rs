use glam::Vec3;

/// One flat piece of a collision mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionTriangle {
    /// Corners.
    pub corners: [Vec3; 3],
    /// Direction the piece faces.
    pub normal: Vec3,
}

impl CollisionTriangle {
    /// How far a point is in front of the plane of the piece, or behind it when it is negative.
    #[must_use]
    pub fn distance(&self, point: Vec3) -> f32 {
        (point - self.corners[0]).dot(self.normal)
    }

    /// Its sides, each one going from a corner to the next one.
    #[must_use]
    pub const fn edges(&self) -> [[Vec3; 2]; 3] {
        let [first, second, third] = self.corners;
        [[first, second], [second, third], [third, first]]
    }

    /// Whether a point is inside the piece, seen from its front.
    #[must_use]
    pub fn contains(&self, point: Vec3) -> bool {
        let sides = self
            .edges()
            .map(|[from, to]| (to - from).cross(point - from).dot(self.normal));
        sides.iter().all(|&side| side >= 0.0) || sides.iter().all(|&side| side <= 0.0)
    }

    /// Height of the piece above the point (`x`, `z`), or `None` when it is not above or below that point.
    #[must_use]
    pub fn height_at(&self, x: f32, z: f32) -> Option<f32> {
        let [first, second, third] = self.corners;
        let side = |from: Vec3, to: Vec3| (x - from.x) * (to.z - from.z) - (z - from.z) * (to.x - from.x);
        let sides = [side(first, second), side(second, third), side(third, first)];
        let is_inside = sides.iter().all(|&side| side <= 0.0) || sides.iter().all(|&side| side >= 0.0);
        if !is_inside || self.normal.y == 0.0 {
            return None;
        }
        let slope = self.normal.x * (first.x - x) + self.normal.z * (first.z - z);
        Some(slope / self.normal.y + first.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slope_has_a_height_only_under_itself() {
        let corners = [Vec3::ZERO, Vec3::new(0.0, 0.0, 10.0), Vec3::new(10.0, 10.0, 0.0)];
        let normal = Vec3::new(-1.0, 1.0, 0.0).normalize();
        let slope = CollisionTriangle { corners, normal };
        let height = slope.height_at(4.0, 2.0).expect("inside");
        assert!((height - 4.0).abs() < 1e-5);
        assert_eq!(slope.height_at(9.0, 9.0), None);
    }

    #[test]
    fn a_piece_contains_what_is_in_front_of_it_or_behind_it() {
        let wall = CollisionTriangle {
            corners: [Vec3::ZERO, Vec3::X * 10.0, Vec3::Y * 10.0],
            normal: Vec3::Z,
        };
        for depth in [-5.0, 0.0, 5.0] {
            let point = Vec3::new(2.0, 2.0, depth);
            assert!(wall.contains(point));
            assert_eq!(wall.distance(point), depth);
            assert!(!wall.contains(Vec3::new(6.0, 6.0, depth)));
        }
    }

    #[test]
    fn a_wall_has_no_height() {
        let corners = [Vec3::ZERO, Vec3::X, Vec3::Y];
        assert_eq!(
            CollisionTriangle {
                corners,
                normal: Vec3::Z
            }
            .height_at(0.5, 0.0),
            None
        );
    }
}
