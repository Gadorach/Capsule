use capsule_content::definition::borg::combat::Shape;
use glam::{Affine3A, Vec3, Vec3Swizzles as _};

/// Least height of the direction of a side something can stand on.
const LEAST_LIFT: f32 = 0.5;
/// Corners of the triangles a side with four corners is made of.
const HALVES: [[usize; 3]; 2] = [[0, 1, 2], [1, 2, 3]];
const DIRECTIONS: [f32; 2] = [-1.0, 1.0];
const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

/// A flat side of a volume that faces up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct FlatSide {
    /// A point of the side.
    origin: Vec3,
    normal: Vec3,
    outline: Outline,
}

/// Form of a side.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Outline {
    /// Everything at most this far from the origin.
    Disc(f32),
    /// The ends of a side, then those of the opposite one in the same direction.
    Corners([Vec3; 4]),
}

impl FlatSide {
    /// The sides of a shape something can stand on, `placement` going from its centre to the world.
    pub(super) fn of(shape: &Shape, placement: &Affine3A, scale: f32) -> Vec<Self> {
        let sides = match *shape {
            Shape::Sphere { .. } | Shape::Capsule { .. } => Vec::new(),
            Shape::Cylinder { half_height, radius } => {
                vec![Self {
                    origin: placement.transform_point3(Vec3::Y * half_height),
                    normal: placement.transform_vector3(Vec3::Y).normalize_or_zero(),
                    outline: Outline::Disc(radius * scale),
                }]
            }
            Shape::Box { half_size } => box_sides(half_size.into(), placement),
            Shape::Quad { corners, radius } => {
                let corners = corners.map(|corner| placement.transform_point3(corner.into()));
                let [first, second, third, _] = corners;
                let normal = (second - first).cross(third - first).normalize_or_zero();
                let corners = corners.map(|corner| corner + normal * radius * scale);
                vec![Self::with_corners(corners, normal)]
            }
        };
        sides
            .into_iter()
            .filter(|side| side.normal.y >= LEAST_LIFT)
            .collect()
    }

    fn with_corners(corners: [Vec3; 4], normal: Vec3) -> Self {
        Self {
            origin: corners.iter().sum::<Vec3>() / corners.len() as f32,
            normal,
            outline: Outline::Corners(corners),
        }
    }

    /// Its middle.
    pub(super) const fn origin(&self) -> Vec3 {
        self.origin
    }

    /// Direction it faces.
    pub(super) const fn normal(&self) -> Vec3 {
        self.normal
    }

    /// Its height, if it is there at a place.
    pub(super) fn height_at(&self, x: f32, z: f32) -> Option<f32> {
        let Self { origin, normal, .. } = *self;
        let height = origin.y - ((x - origin.x) * normal.x + (z - origin.z) * normal.z) / normal.y;
        let place = Vec3::new(x, height, z);
        let is_there = match self.outline {
            Outline::Disc(radius) => place.distance(origin) <= radius,
            Outline::Corners(corners) => HALVES
                .iter()
                .any(|half| is_in_triangle(half.map(|corner| corners[corner]), place)),
        };
        is_there.then_some(height)
    }
}

/// The six sides of a box, each one facing out of it.
fn box_sides(half_size: Vec3, placement: &Affine3A) -> Vec<FlatSide> {
    let axes = AXES.into_iter().enumerate();
    let sides = axes.flat_map(|(index, axis)| DIRECTIONS.map(|direction| (index, axis * direction)));
    sides
        .map(|(index, axis)| {
            let (across, along) = (AXES[(index + 1) % AXES.len()], AXES[(index + 2) % AXES.len()]);
            let corner = |x: f32, z: f32| {
                let corner = (axis + across * x + along * z) * half_size;
                placement.transform_point3(corner)
            };
            let corners = [
                corner(-1.0, -1.0),
                corner(-1.0, 1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
            ];
            let normal = placement.transform_vector3(axis).normalize_or_zero();
            FlatSide::with_corners(corners, normal)
        })
        .collect()
}

/// Whether a place is inside a triangle seen from above.
fn is_in_triangle(corners: [Vec3; 3], place: Vec3) -> bool {
    let [first, second, third] = corners.map(|corner| corner.xz() - place.xz());
    let turns = [
        first.perp_dot(second),
        second.perp_dot(third),
        third.perp_dot(first),
    ];
    turns.iter().all(|&turn| turn >= 0.0) || turns.iter().all(|&turn| turn <= 0.0)
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use glam::Quat;

    use super::*;

    fn height_at(shape: Shape, turn: Quat, x: f32, z: f32) -> Option<f32> {
        let placement = Affine3A::from_rotation_translation(turn, Vec3::new(1000.0, 50.0, 0.0));
        let sides = FlatSide::of(&shape, &placement, 1.0);
        let heights = sides.iter().filter_map(|side| side.height_at(x, z));
        heights.map(f32::round).max_by(f32::total_cmp)
    }

    const PLANK: Shape = Shape::Box {
        half_size: [100.0, 300.0, 10.0],
    };

    #[test]
    fn a_box_turns_with_what_carries_it() {
        let turn = Quat::from_rotation_y(FRAC_PI_2);
        assert_eq!(height_at(PLANK, turn, 1000.0, 90.0), Some(350.0));
        assert_eq!(height_at(PLANK, turn, 1090.0, 0.0), None);
    }

    #[test]
    fn the_side_of_a_box_that_faces_up_is_the_one_that_holds() {
        let lying = Quat::from_rotation_x(FRAC_PI_2);
        assert_eq!(height_at(PLANK, lying, 1000.0, 290.0), Some(60.0));
        let tilted = Quat::from_rotation_x(0.2);
        assert_eq!(height_at(PLANK, tilted, 1000.0, 59.6), Some(344.0));
        assert_eq!(height_at(PLANK, tilted, 1000.0, 65.0), Some(343.0));
    }

    #[test]
    fn a_disc_goes_as_far_on_every_side() {
        let disc = Shape::Cylinder {
            half_height: 5.0,
            radius: 100.0,
        };
        assert_eq!(height_at(disc, Quat::IDENTITY, 1070.0, 70.0), Some(55.0));
        assert_eq!(height_at(disc, Quat::IDENTITY, 1080.0, 80.0), None);
        assert_eq!(
            height_at(disc, Quat::from_rotation_x(FRAC_PI_2), 1000.0, 0.0),
            None
        );
    }

    #[test]
    fn a_wing_holds_over_both_of_its_halves() {
        let wing = Shape::Quad {
            corners: [
                [-100.0, 0.0, -100.0],
                [-100.0, 0.0, 100.0],
                [100.0, 0.0, -100.0],
                [100.0, 0.0, 50.0],
            ],
            radius: 10.0,
        };
        for (x, z) in [(910.0, -80.0), (910.0, 80.0), (1090.0, -80.0), (1090.0, 40.0)] {
            assert_eq!(height_at(wing, Quat::IDENTITY, x, z), Some(60.0), "{x} {z}");
        }
        assert_eq!(height_at(wing, Quat::IDENTITY, 1090.0, 80.0), None);
    }
}
