use glam::Vec3;

use crate::mesh::element::{EditVertex, VertexWeights};

/// Largest distance between two vertices that are the same one, as a share of the size of the part.
const REACH: f32 = 2.0e-6;
/// Largest difference between the shares of a joint in two vertices that are the same one.
const WEIGHT_REACH: f32 = 1.0e-3;

/// How close the vertices of a part that are the same one are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WeldReach(pub(crate) f32);

impl WeldReach {
    /// The one of a part, given its places.
    pub(super) fn of(places: impl Iterator<Item = Vec3>) -> Self {
        Self::of_size(places.map(|place| place.abs().max_element()).fold(0.0, f32::max))
    }

    /// The one of a part whose farthest vertex is at a distance along an axis.
    pub(crate) fn of_size(largest: f32) -> Self {
        Self((largest * REACH).max(f32::MIN_POSITIVE))
    }

    /// Whether two vertices are the same one: they are at the same place, and the same joints carry them.
    pub(crate) fn welds(self, first: &EditVertex, second: &EditVertex) -> bool {
        first.position.abs_diff_eq(second.position, self.0) && carries_alike(&first.weights, &second.weights)
    }
}

/// Whether the same joints carry two vertices, with the same shares.
fn carries_alike(first: &VertexWeights, second: &VertexWeights) -> bool {
    let joints = first.shares().chain(second.shares());
    joints
        .map(|(joint, _)| (first.of_joint(joint) - second.of_joint(joint)).abs())
        .all(|difference| difference <= WEIGHT_REACH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertices_are_the_same_as_far_as_their_part_is_large() {
        let vertex = |x: f32, joint| EditVertex {
            position: Vec3::X * x,
            weights: VertexWeights::whole(joint),
        };
        let reach = WeldReach::of([Vec3::Y * -1000.0, Vec3::X].into_iter());
        assert!(reach.welds(&vertex(1.0, 2), &vertex(1.001, 2)));
        assert!(!reach.welds(&vertex(1.0, 2), &vertex(1.001, 3)));
        assert!(!reach.welds(&vertex(1.0, 2), &vertex(1.01, 2)));
    }
}
