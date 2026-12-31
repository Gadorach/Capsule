use std::collections::{BTreeMap, BTreeSet};

use glam::{Affine3A, Mat3, Vec3};
use slotmap::SecondaryMap;

use crate::mesh::EditMesh;
use crate::mesh::element::VertexKey;

/// Makes the vertices follow the joints that carry them, and tells whether any does.
pub(crate) fn carry(mesh: &mut EditMesh, steps: &BTreeMap<u16, Affine3A>) -> bool {
    let mut moves: SecondaryMap<VertexKey, Affine3A> = SecondaryMap::new();
    for (key, vertex) in &mesh.vertices {
        if !vertex
            .weights
            .shares()
            .any(|(joint, _)| steps.contains_key(&joint))
        {
            continue;
        }
        let mut sum = Affine3A::from_mat3(Mat3::ZERO);
        for (joint, share) in vertex.weights.shares() {
            let step = steps.get(&joint).copied().unwrap_or(Affine3A::IDENTITY);
            sum.matrix3 += step.matrix3 * share;
            sum.translation += step.translation * share;
        }
        moves.insert(key, sum);
    }
    for (key, step) in &moves {
        let vertex = &mut mesh.vertices[key];
        vertex.position = step.transform_point3(vertex.position);
    }
    let mirrored: BTreeSet<_> = moves
        .iter()
        .filter(|(_, step)| step.matrix3.determinant() < 0.0)
        .map(|(vertex, _)| vertex)
        .collect();
    for face in mesh.faces.values_mut() {
        for corner in &mut face.corners {
            if let Some(step) = moves.get(corner.vertex) {
                let turn = Mat3::from(step.matrix3).inverse().transpose();
                let normal = (turn * corner.normal).try_normalize();
                corner.normal = normal
                    .filter(|normal: &Vec3| normal.is_finite())
                    .unwrap_or(corner.normal);
            }
        }
        // Faces that are turned inside out go the other way, so that they still look outside.
        if !mirrored.is_empty() && face.vertices().all(|vertex| mirrored.contains(&vertex)) {
            face.flip();
            for corner in &mut face.corners {
                corner.normal = -corner.normal;
            }
        }
    }
    !moves.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::testing::two_parts;

    #[test]
    fn vertices_follow_the_joints_that_carry_them() {
        let geometry = two_parts().geometry(0).expect("a part");
        let mut mesh = EditMesh::clone(&geometry);
        let step = |joint| BTreeMap::from([(joint, Affine3A::from_translation(Vec3::Z * 2.0))]);
        assert!(!carry(&mut mesh, &step(0)));
        assert!(carry(&mut mesh, &step(1)));
        assert!(mesh.vertices.values().all(|vertex| vertex.position.z == 2.0));
    }

    #[test]
    fn faces_seen_in_a_mirror_still_look_outside() {
        let geometry = two_parts().geometry(0).expect("a part");
        let mut mesh = EditMesh::clone(&geometry);
        let looks = |mesh: &EditMesh| {
            let faces = mesh.faces.iter();
            faces
                .map(|(key, face)| (mesh.polygon(key).normal(), face.corners[0].normal))
                .collect::<Vec<_>>()
        };
        let before = looks(&mesh);
        let mirror = Affine3A::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        carry(&mut mesh, &BTreeMap::from([(1, mirror)]));
        for (before, after) in before.iter().zip(looks(&mesh)) {
            assert!(before.0.abs_diff_eq(after.0, 1e-5) && before.1.abs_diff_eq(after.1, 1e-5));
        }
    }
}
