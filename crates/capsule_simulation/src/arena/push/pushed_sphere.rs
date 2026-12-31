use capsule_model::collision::{CollisionMesh, CollisionTriangle};
use glam::Vec3;

/// Share of a cell on each side of a sphere the pieces are looked for in, unless it is larger.
const LEAST_REACH: f32 = 0.5;

/// A sphere that the pieces of a stage push one after another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PushedSphere {
    pub(super) centre: Vec3,
    pub(super) radius: f32,
}

impl PushedSphere {
    /// The pieces of a mesh that are near enough to touch it.
    ///
    /// A piece that touches several cells comes several times.
    pub(super) fn pieces<'a>(
        &self,
        mesh: &'a CollisionMesh,
    ) -> impl Iterator<Item = &'a CollisionTriangle> + use<'a> {
        let least = mesh.cell_size * LEAST_REACH;
        let reach = if self.radius < least {
            least
        } else {
            (self.radius / mesh.cell_size).ceil() * mesh.cell_size
        };
        mesh.triangles_around(self.centre.x, self.centre.z, reach)
    }

    /// Moves it out of a piece it is in front of and touches, `note` being told each of its movements.
    ///
    /// Beside the piece, it goes away from each of its sides in turn.
    pub(super) fn leave(&mut self, piece: &CollisionTriangle, mut note: impl FnMut(Vec3)) {
        let distance = piece.distance(self.centre);
        if !(0.0..=self.radius).contains(&distance) {
            return;
        }
        if piece.contains(self.centre) {
            note(self.move_by(piece.normal * (self.radius - distance)));
            return;
        }
        for [from, to] in piece.edges() {
            if let Some(point) = self.touched_point(from, to) {
                let away = (self.centre - point).normalize_or_zero();
                note(self.move_by(point + away * self.radius - self.centre));
            }
        }
    }

    fn move_by(&mut self, movement: Vec3) -> Vec3 {
        self.centre += movement;
        movement
    }

    /// The point of a side that it goes away from, if it touches this side.
    ///
    /// Beyond the ends of the side, only its first corner stops it.
    fn touched_point(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let side = to - from;
        let nearest = from + side * ((self.centre - from).dot(side) / side.length_squared());
        let is_beyond = (nearest - from).dot(nearest - to) >= 0.0;
        let point = if is_beyond { from } else { nearest };
        (self.touches(nearest) && self.touches(point)).then_some(point)
    }

    fn touches(&self, point: Vec3) -> bool {
        point.distance_squared(self.centre) <= self.radius * self.radius
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RADIUS: f32 = 10.0;

    /// A piece that faces X, with a level side at the height 0 and a corner at the height 200.
    fn wall() -> CollisionTriangle {
        CollisionTriangle {
            corners: [
                Vec3::new(0.0, 0.0, 100.0),
                Vec3::new(0.0, 0.0, -100.0),
                Vec3::new(0.0, 200.0, 0.0),
            ],
            normal: Vec3::X,
        }
    }

    /// Where a sphere is once it has left the wall, and the number of its movements.
    fn leave(centre: Vec3) -> (Vec3, usize) {
        let mut sphere = PushedSphere {
            centre,
            radius: RADIUS,
        };
        let mut movements = Vec::new();
        sphere.leave(&wall(), |movement| movements.push(movement));
        let whole = centre + movements.iter().sum::<Vec3>();
        assert!(whole.abs_diff_eq(sphere.centre, 1e-3), "{whole}");
        (sphere.centre, movements.len())
    }

    #[test]
    fn a_piece_pushes_what_is_in_front_of_it_along_its_direction() {
        assert_eq!(leave(Vec3::new(3.0, 50.0, 4.0)), (Vec3::new(10.0, 50.0, 4.0), 1));
        assert_eq!(leave(Vec3::new(10.5, 50.0, 4.0)).1, 0);
        // What is behind it goes on.
        assert_eq!(leave(Vec3::new(-1.0, 50.0, 4.0)).1, 0);
    }

    #[test]
    fn a_side_pushes_what_is_beside_the_piece_in_every_direction() {
        let (pushed, movements) = leave(Vec3::new(3.0, -4.0, 0.0));
        assert!(pushed.abs_diff_eq(Vec3::new(6.0, -8.0, 0.0), 1e-3), "{pushed}");
        assert_eq!(movements, 1);
    }

    #[test]
    fn a_corner_pushes_what_is_beyond_the_side_that_starts_there() {
        let (pushed, _) = leave(Vec3::new(3.0, -1.0, 104.0));
        let corner = Vec3::new(0.0, 0.0, 100.0);
        assert!((pushed.distance(corner) - RADIUS).abs() < 1e-3, "{pushed}");
    }
}
