use std::collections::{BTreeMap, BTreeSet};

use crate::mesh::EditMesh;
use crate::mesh::element::VertexKey;

/// Every vertex that some vertices reach through edges.
#[must_use]
pub fn linked_vertices(mesh: &EditMesh, seeds: impl IntoIterator<Item = VertexKey>) -> BTreeSet<VertexKey> {
    let mut around: BTreeMap<VertexKey, Vec<VertexKey>> = BTreeMap::new();
    for edge in mesh.edges().keys() {
        for end in edge.ends() {
            around.entry(end).or_default().push(edge.other(end));
        }
    }
    let mut found = BTreeSet::new();
    let mut reached: Vec<_> = seeds.into_iter().collect();
    while let Some(vertex) = reached.pop() {
        if found.insert(vertex) {
            reached.extend(around.get(&vertex).into_iter().flatten());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::{cube, grid};

    #[test]
    fn a_shape_apart_is_not_reached() {
        let (mut mesh, vertices) = grid(2, 2);
        for (key, face) in cube().faces {
            let _ = key;
            let mut face = face;
            for corner in &mut face.corners {
                corner.vertex = mesh.vertices.insert(crate::mesh::element::EditVertex::default());
            }
            mesh.add_face(face);
        }
        let found = linked_vertices(&mesh, [vertices[4]]);
        assert_eq!(found, vertices.into_iter().collect());
    }
}
