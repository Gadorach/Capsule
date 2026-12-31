use crate::hsd::ArchiveWriter;
use crate::mesh::decode::{INFLUENCE_SIZE, INFLUENCE_WEIGHT};
use crate::mesh::{Mesh, Vertex};

/// The joints that move a vertex, which are never none, with the bits of their shares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct JointGroup(pub(super) Vec<(usize, u32)>);

impl JointGroup {
    /// A joint that moves all of a vertex.
    pub(super) fn whole(joint: usize) -> Self {
        Self(vec![(joint, 1.0_f32.to_bits())])
    }

    /// The joints that move a vertex of a surface.
    pub(super) fn of(mesh: &Mesh, vertex: &Vertex) -> Self {
        let shares = vertex.joints.iter().zip(vertex.weights);
        let shares = shares.filter(|(_, weight)| *weight > 0.0);
        let group: Vec<_> = shares
            .map(|(joint, weight)| (usize::from(*joint), weight.to_bits()))
            .collect();
        if group.is_empty() {
            Self::whole(mesh.joint)
        } else {
            Self(group)
        }
    }

    /// The only joint of the group.
    pub(super) fn only(&self) -> Option<usize> {
        match self.0[..] {
            [(joint, _)] => Some(joint),
            _ => None,
        }
    }

    /// Writes the group, `place` telling where a joint is in the file.
    pub(super) fn write(&self, writer: &mut ArchiveWriter, place: impl Fn(usize) -> Option<usize>) -> usize {
        // The last one is empty, which ends the group.
        let list = writer.structure((self.0.len() + 1) * INFLUENCE_SIZE);
        for (position, (joint, weight)) in self.0.iter().enumerate() {
            let entry = list + position * INFLUENCE_SIZE;
            writer.point_to_any(entry, place(*joint));
            writer.set(entry + INFLUENCE_WEIGHT, weight.to_be_bytes());
        }
        list
    }
}
