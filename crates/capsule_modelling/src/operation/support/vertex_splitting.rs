use std::collections::{BTreeMap, BTreeSet};

use crate::mesh::EditMesh;
use crate::mesh::element::{EditFace, FaceKey, VertexKey};

/// Gives some faces vertices of their own, and returns what those they shared with other faces have become.
pub(crate) fn split_off(mesh: &mut EditMesh, faces: &BTreeSet<FaceKey>) -> BTreeMap<VertexKey, VertexKey> {
    let others = mesh.faces.iter().filter(|(face, _)| !faces.contains(face));
    let others = others.flat_map(|(_, face)| face.vertices());
    let loose = mesh.loose_edges.iter().flat_map(|edge| edge.ends());
    let others: BTreeSet<_> = others.chain(loose).collect();
    let own = faces.iter().filter_map(|face| mesh.faces.get(*face));
    let shared: BTreeSet<_> = own
        .flat_map(EditFace::vertices)
        .filter(|vertex| others.contains(vertex))
        .collect();
    let copies: BTreeMap<_, _> = shared
        .into_iter()
        .map(|vertex| (vertex, mesh.copy_vertex(vertex)))
        .collect();
    for face in faces {
        let corners = mesh.faces.get_mut(*face).into_iter();
        for corner in corners.flat_map(|face| &mut face.corners) {
            corner.vertex = copies.get(&corner.vertex).copied().unwrap_or(corner.vertex);
        }
    }
    copies
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::grid;

    #[test]
    fn faces_that_are_split_off_share_nothing_with_the_others() {
        let (mut mesh, vertices) = grid(2, 1);
        let first = mesh.faces.keys().next().expect("a face");
        let copies = split_off(&mut mesh, &[first].into());
        assert_eq!(
            copies.keys().copied().collect::<Vec<_>>(),
            [vertices[1], vertices[4]]
        );
        assert_eq!(mesh.vertices.len(), 8);
        assert!(mesh.edges().values().all(|faces| faces.len() == 1));
        assert!(mesh.is_sound());
    }
}
