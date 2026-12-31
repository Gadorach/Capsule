use std::collections::{BTreeMap, BTreeSet};

use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, EditFace, FaceCorner, FaceKey, VertexKey};

/// A side of a face, with none of the faces of its set across it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::operation) struct RimSide {
    /// The face.
    pub(in crate::operation) face: FaceKey,
    /// The position of its corner at the start of the side.
    pub(in crate::operation) corner: usize,
    /// The vertices of the side, as the face goes.
    pub(in crate::operation) ends: [VertexKey; 2],
}

/// The sides around a set of faces.
pub(in crate::operation) fn rim_sides(mesh: &EditMesh, faces: &BTreeSet<FaceKey>) -> Vec<RimSide> {
    let mut counts: BTreeMap<EdgeKey, usize> = BTreeMap::new();
    let those = || faces.iter().filter_map(|key| Some((*key, mesh.faces.get(*key)?)));
    for edge in those().flat_map(|(_, face)| face.edges()) {
        *counts.entry(edge).or_default() += 1;
    }
    let sides = those().flat_map(|(face, shape)| {
        let sides = shape.sides().enumerate();
        sides.map(move |(corner, ends)| RimSide { face, corner, ends })
    });
    sides
        .filter(
            |RimSide {
                 ends: [first, second],
                 ..
             }| counts[&EdgeKey::new(*first, *second)] == 1,
        )
        .collect()
}

/// The face between a side and the one it has become, which looks as the face it was a side of.
///
/// `outer` and `inner` are the corners of the side before and after, in the order of the face.
pub(in crate::operation) fn side_face(
    surface: usize,
    [first, second]: [FaceCorner; 2],
    [first_inner, second_inner]: [FaceCorner; 2],
) -> EditFace {
    EditFace {
        surface,
        corners: vec![second_inner, first_inner, first, second],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::grid;

    #[test]
    fn the_rim_goes_around_the_faces() {
        let (mesh, vertices) = grid(3, 1);
        let faces: Vec<_> = mesh.faces.keys().collect();
        let rim = rim_sides(&mesh, &[faces[0], faces[1]].into());
        assert_eq!(rim.len(), 6);
        assert!(rim.iter().any(|side| side.ends == [vertices[6], vertices[2]]));
        let inner = EdgeKey::new(vertices[1], vertices[5]);
        assert!(
            rim.iter()
                .all(|side| EdgeKey::new(side.ends[0], side.ends[1]) != inner)
        );
    }
}
