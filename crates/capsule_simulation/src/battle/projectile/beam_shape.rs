use glam::{Affine3A, Mat3, Vec3};

use crate::battle::orientation::pointing_along;

/// Size of a projectile that stretches from the place it leaves.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct BeamShape {
    /// Distance from its tip to its end.
    pub(super) length: f32,
    /// What the width of its piece is multiplied by.
    pub(super) width: f32,
}

impl BeamShape {
    /// The shape on the way to another one, `share` going from 0 to 1.
    pub(super) fn towards(&self, next: &Self, share: f32) -> Self {
        let between = |before: f32, after: f32| before + (after - before) * share;
        Self {
            length: between(self.length, next.length),
            width: between(self.width, next.width),
        }
    }

    /// Transform from a piece of a length to the world, for a beam that goes along `way` to its `tip`.
    pub(super) fn placement(&self, piece_length: f32, way: Vec3, tip: Vec3) -> Affine3A {
        let size = Vec3::new(self.width, self.width, self.length / piece_length);
        Affine3A::from_mat3_translation(pointing_along(way) * Mat3::from_diagonal(size), tip)
    }

    /// Transform from a piece of a length to the world, for a beam that starts at `origin` and goes along `way`.
    pub(super) fn placement_from(&self, piece_length: f32, way: Vec3, origin: Vec3) -> Affine3A {
        let size = Vec3::new(self.width, self.width, self.length / piece_length);
        Affine3A::from_mat3_translation(pointing_along(way) * Mat3::from_diagonal(size), origin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_is_stretched_behind_the_tip() {
        let shape = BeamShape {
            length: 40.0,
            width: 2.0,
        };
        let placement = shape.placement(20.0, Vec3::X, Vec3::new(100.0, 5.0, 0.0));
        let end = placement.transform_point3(Vec3::new(0.0, 1.0, -20.0));
        assert!(end.abs_diff_eq(Vec3::new(60.0, 7.0, 0.0), 0.001), "{end}");
    }

    #[test]
    fn a_shape_changes_little_by_little() {
        let before = BeamShape {
            length: 10.0,
            width: 1.0,
        };
        let after = BeamShape {
            length: 30.0,
            width: 0.0,
        };
        let middle = before.towards(&after, 0.5);
        assert_eq!((middle.length, middle.width), (20.0, 0.5));
    }
}
