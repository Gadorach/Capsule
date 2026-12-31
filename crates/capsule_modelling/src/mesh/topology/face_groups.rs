use std::collections::{BTreeMap, BTreeSet};

use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, FaceKey};

/// The faces of a set, gathered with those they reach through edges they share.
///
/// `crosses` tells which edges are gone through.
#[must_use]
pub fn face_groups(
    mesh: &EditMesh,
    faces: &BTreeSet<FaceKey>,
    crosses: impl Fn(EdgeKey) -> bool,
) -> Vec<BTreeSet<FaceKey>> {
    let mut around: BTreeMap<EdgeKey, Vec<FaceKey>> = BTreeMap::new();
    let edges = |face: FaceKey| mesh.faces.get(face).into_iter().flat_map(|face| face.edges());
    for face in faces {
        for edge in edges(*face).filter(|edge| crosses(*edge)) {
            around.entry(edge).or_default().push(*face);
        }
    }
    let mut left = faces.clone();
    let mut groups = Vec::new();
    while let Some(first) = left.pop_first() {
        let mut group = BTreeSet::from([first]);
        let mut reached = vec![first];
        while let Some(face) = reached.pop() {
            let others = edges(face).filter_map(|edge| around.get(&edge)).flatten();
            for other in others {
                if left.remove(other) {
                    group.insert(*other);
                    reached.push(*other);
                }
            }
        }
        groups.push(group);
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::grid;

    #[test]
    fn faces_that_share_no_edge_are_apart() {
        let (mesh, _) = grid(3, 1);
        let faces: Vec<_> = mesh.faces.keys().collect();
        let all: BTreeSet<_> = faces.iter().copied().collect();
        assert_eq!(face_groups(&mesh, &all, |_| true), std::slice::from_ref(&all));
        assert_eq!(face_groups(&mesh, &all, |_| false).len(), 3);
        let ends = BTreeSet::from([faces[0], faces[2]]);
        assert_eq!(face_groups(&mesh, &ends, |_| true).len(), 2);
    }
}
