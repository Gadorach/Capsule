use glam::{Affine3A, Quat, Vec3, Vec3A};
use ufbx::Transform;

use super::numbers;

/// Largest difference between two places that are the same one, as a share of their numbers.
const SAME_PLACE: f32 = 1.0e-4;

/// Where a node is from the one that holds it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct NodePlace {
    pub(super) translation: Vec3,
    pub(super) rotation: Quat,
    pub(super) scale: Vec3,
}

impl NodePlace {
    /// The place that a file gives.
    pub(super) const fn of(place: &Transform) -> Self {
        Self {
            translation: numbers::vector(place.translation),
            rotation: numbers::rotation(place.rotation),
            scale: numbers::vector(place.scale),
        }
    }

    /// The place that a matrix leads to.
    pub(super) fn of_matrix(matrix: &Affine3A) -> Self {
        let (scale, rotation, translation) = matrix.to_scale_rotation_translation();
        Self {
            translation,
            rotation,
            scale,
        }
    }

    pub(super) fn matrix(&self) -> Affine3A {
        Affine3A::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
}

/// Whether two matrices lead to the same place, but for what the programs round.
pub(super) fn is_same_place(first: &Affine3A, second: &Affine3A) -> bool {
    let axes = |matrix: &Affine3A| {
        [
            matrix.matrix3.x_axis,
            matrix.matrix3.y_axis,
            matrix.matrix3.z_axis,
        ]
    };
    let largest = |columns: &[Vec3A]| columns.iter().map(|column| column.length()).fold(0.0, f32::max);
    let (first_axes, second_axes) = (axes(first), axes(second));
    let size = largest(&first_axes).max(largest(&second_axes));
    let distance = size.max(largest(&[first.translation, second.translation]));
    let mut pairs = first_axes.iter().zip(second_axes);
    pairs.all(|(first, second)| first.abs_diff_eq(second, size * SAME_PLACE))
        && first
            .translation
            .abs_diff_eq(second.translation, distance * SAME_PLACE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_the_same_but_for_what_is_rounded() {
        let place = |turn: f32, x: f32| NodePlace {
            translation: Vec3::new(x, 0.0, 0.0),
            rotation: Quat::from_rotation_y(turn),
            scale: Vec3::splat(2.0),
        };
        let own = place(0.5, 300.0).matrix();
        assert!(is_same_place(&own, &place(0.50001, 300.001).matrix()));
        assert!(!is_same_place(&own, &place(0.51, 300.0).matrix()));
        assert!(!is_same_place(&own, &place(0.5, 301.0).matrix()));
        let read = NodePlace::of_matrix(&own);
        assert!(is_same_place(&own, &read.matrix()));
        assert!((read.scale - Vec3::splat(2.0)).length() < 1e-5);
    }
}
