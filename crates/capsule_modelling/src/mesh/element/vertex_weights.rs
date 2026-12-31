use std::collections::BTreeMap;

use capsule_model::mesh::JOINTS_PER_VERTEX;

/// Least share a joint keeps.
const LEAST_WEIGHT: f32 = 1.0e-4;

/// The joints that carry a vertex, by their positions in its part, with shares that add up to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VertexWeights {
    joints: [u16; JOINTS_PER_VERTEX],
    weights: [f32; JOINTS_PER_VERTEX],
}

impl Default for VertexWeights {
    fn default() -> Self {
        Self::whole(0)
    }
}

impl VertexWeights {
    /// The weights of a vertex that a single joint carries.
    #[must_use]
    pub const fn whole(joint: u16) -> Self {
        let mut weights = [0.0; JOINTS_PER_VERTEX];
        weights[0] = 1.0;
        Self {
            joints: [joint; JOINTS_PER_VERTEX],
            weights,
        }
    }

    /// The weights made of some shares, of which the greatest are kept and made to add up to 1.
    ///
    /// There is none when no share is left.
    #[must_use]
    pub fn of(shares: impl IntoIterator<Item = (u16, f32)>) -> Option<Self> {
        let mut sums = BTreeMap::new();
        for (joint, weight) in shares {
            *sums.entry(joint).or_insert(0.0) += weight;
        }
        let mut sums: Vec<_> = sums
            .into_iter()
            .filter(|(_, weight)| *weight >= LEAST_WEIGHT)
            .collect();
        sums.sort_by(|(first, larger), (second, weight)| weight.total_cmp(larger).then(first.cmp(second)));
        sums.truncate(JOINTS_PER_VERTEX);
        let whole: f32 = sums.iter().map(|(_, weight)| weight).sum();
        let (first, _) = *sums.first()?;
        let mut weights = Self {
            joints: [first; JOINTS_PER_VERTEX],
            weights: [0.0; JOINTS_PER_VERTEX],
        };
        for (slot, (joint, weight)) in sums.into_iter().enumerate() {
            weights.joints[slot] = joint;
            weights.weights[slot] = weight / whole;
        }
        Some(weights)
    }

    /// The weights of a place between vertices, given their shares.
    #[must_use]
    pub fn blend(vertices: impl IntoIterator<Item = (Self, f32)>) -> Self {
        let vertices = vertices.into_iter();
        let shares = vertices.flat_map(|(weights, share)| {
            let joints = weights.shares();
            joints.map(move |(joint, weight)| (joint, weight * share))
        });
        Self::of(shares).unwrap_or_default()
    }

    /// The joints that carry the vertex, with their shares.
    pub fn shares(&self) -> impl Iterator<Item = (u16, f32)> + use<> {
        let joints = self.joints.into_iter().zip(self.weights);
        joints.filter(|(_, weight)| *weight > 0.0)
    }

    /// The share of a joint.
    #[must_use]
    pub fn of_joint(&self, joint: u16) -> f32 {
        let shares = self.shares().filter(|(other, _)| *other == joint);
        shares.map(|(_, weight)| weight).sum()
    }

    /// The weights once a joint has a share, the others sharing what is left.
    ///
    /// The joint keeps everything when there is no other one.
    #[must_use]
    pub fn with(&self, joint: u16, weight: f32) -> Self {
        let weight = weight.clamp(0.0, 1.0);
        let others: f32 = self.shares().map(|(_, weight)| weight).sum::<f32>() - self.of_joint(joint);
        if others <= LEAST_WEIGHT {
            return Self::whole(joint);
        }
        let others = self
            .shares()
            .filter(|(other, _)| *other != joint)
            .map(|(other, share)| (other, share / others * (1.0 - weight)));
        Self::of(others.chain([(joint, weight)])).unwrap_or(*self)
    }

    /// The same weights for joints that have changed positions.
    #[must_use]
    pub fn moved(&self, joint: impl Fn(u16) -> u16) -> Self {
        Self {
            joints: self.joints.map(joint),
            weights: self.weights,
        }
    }

    /// The joints and their shares, as a surface stores them.
    #[must_use]
    pub const fn stored(&self) -> ([u16; JOINTS_PER_VERTEX], [f32; JOINTS_PER_VERTEX]) {
        (self.joints, self.weights)
    }

    /// The weights a surface has stored.
    #[must_use]
    pub const fn from_stored(joints: [u16; JOINTS_PER_VERTEX], weights: [f32; JOINTS_PER_VERTEX]) -> Self {
        Self { joints, weights }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_greatest_shares_are_kept_and_add_up_to_1() {
        let shares = [(0, 0.1), (1, 0.5), (2, 0.2), (3, 0.05), (4, 0.3)];
        let weights = VertexWeights::of(shares).expect("some weights");
        let kept: Vec<_> = weights.shares().map(|(joint, _)| joint).collect();
        assert_eq!(kept, [1, 4, 2, 0]);
        let whole: f32 = weights.shares().map(|(_, weight)| weight).sum();
        assert!((whole - 1.0).abs() < 1e-6);
        assert_eq!(VertexWeights::of([(3, 0.0)]), None);
    }

    #[test]
    fn a_joint_takes_its_share_from_the_others() {
        let weights = VertexWeights::of([(1, 0.6), (2, 0.4)]).expect("some weights");
        let changed = weights.with(3, 0.5);
        assert!((changed.of_joint(1) - 0.3).abs() < 1e-6);
        assert!((changed.of_joint(3) - 0.5).abs() < 1e-6);
        assert_eq!(weights.with(1, 1.0), VertexWeights::whole(1));
        assert_eq!(VertexWeights::whole(5).with(5, 0.2), VertexWeights::whole(5));
        assert_eq!(weights.with(1, 0.0), VertexWeights::whole(2));
    }

    #[test]
    fn a_place_between_two_vertices_has_joints_of_both() {
        let middle = VertexWeights::blend([(VertexWeights::whole(1), 0.75), (VertexWeights::whole(6), 0.25)]);
        assert_eq!(middle.shares().collect::<Vec<_>>(), [(1, 0.75), (6, 0.25)]);
    }
}
