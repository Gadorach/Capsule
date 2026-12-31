use std::collections::{BTreeMap, BTreeSet};

use glam::{Affine3A, Mat3, Quat, Vec3};

use crate::mesh::EditMesh;
use crate::mesh::element::{EditFace, FaceKey, VertexKey};

/// Least cosine between the normals of two corners that are lit as one.
const SAME: f32 = 0.9995;

/// Keeps the way faces are lit while their vertices move: what was smooth stays smooth, and what was sharp sharp.
#[derive(Debug, Clone, PartialEq, Default)]
pub(in crate::operation) struct NormalKeeper {
    corners: Vec<KeptCorner>,
}

/// A corner whose normal has to follow.
#[derive(Debug, Clone, PartialEq)]
struct KeptCorner {
    face: FaceKey,
    corner: usize,
    /// The corners at the same vertex that are lit as it is, itself included.
    group: Vec<(FaceKey, usize)>,
    /// Where these faces looked, all together.
    shape: Vec3,
    /// The normal it had.
    normal: Vec3,
    /// Whether every vertex of these faces moves.
    is_whole: bool,
}

impl NormalKeeper {
    /// Remembers how the faces around some vertices are lit.
    pub(in crate::operation) fn new(mesh: &EditMesh, moved: &BTreeSet<VertexKey>) -> Self {
        let changes = |face: &EditFace| face.vertices().any(|vertex| moved.contains(&vertex));
        let changed: BTreeMap<_, _> = mesh.faces.iter().filter(|(_, face)| changes(face)).collect();
        let vertices: BTreeSet<_> = changed.values().flat_map(|face| face.vertices()).collect();
        let mut around: BTreeMap<VertexKey, Vec<(FaceKey, usize)>> = BTreeMap::new();
        for (key, face) in &mesh.faces {
            for (corner, vertex) in face.vertices().enumerate() {
                if vertices.contains(&vertex) {
                    around.entry(vertex).or_default().push((key, corner));
                }
            }
        }
        let normal = |(face, corner): (FaceKey, usize)| mesh.faces[face].corners[corner].normal;
        let is_whole = |face: FaceKey| mesh.faces[face].vertices().all(|vertex| moved.contains(&vertex));
        let mut corners = Vec::new();
        for around in around.values() {
            for own in around {
                let lit = normal(*own);
                let is_same = |other: &(FaceKey, usize)| other == own || normal(*other).dot(lit) > SAME;
                let group: Vec<_> = around.iter().copied().filter(is_same).collect();
                if !group.iter().any(|(face, _)| changed.contains_key(face)) {
                    continue;
                }
                corners.push(KeptCorner {
                    face: own.0,
                    corner: own.1,
                    shape: shape(mesh, &group),
                    normal: lit,
                    is_whole: group.iter().all(|(face, _)| is_whole(*face)),
                    group,
                });
            }
        }
        Self { corners }
    }

    /// Turns the normals as the faces have turned.
    ///
    /// `whole` is what has happened to every vertex that has moved, when the same has happened to them all.
    pub(in crate::operation) fn follow(&self, mesh: &mut EditMesh, whole: Option<Affine3A>) {
        let turn = whole.map(|whole| Mat3::from(whole.matrix3).inverse().transpose());
        for kept in &self.corners {
            let normal = match turn.filter(|turn| kept.is_whole && turn.is_finite()) {
                Some(turn) => (turn * kept.normal).normalize_or_zero(),
                None => {
                    let shape = shape(mesh, &kept.group);
                    if kept.shape == Vec3::ZERO || kept.normal == Vec3::ZERO {
                        shape
                    } else if shape == Vec3::ZERO {
                        kept.normal
                    } else {
                        Quat::from_rotation_arc(kept.shape, shape) * kept.normal
                    }
                }
            };
            let face = mesh.faces.get_mut(kept.face);
            if let Some(corner) = face.and_then(|face| face.corners.get_mut(kept.corner)) {
                corner.normal = normal;
            }
        }
    }
}

/// Where some faces look around a vertex they share, each one counting as much as its angle there.
pub(in crate::operation) fn shape(mesh: &EditMesh, corners: &[(FaceKey, usize)]) -> Vec3 {
    let sum: Vec3 = corners
        .iter()
        .map(|(face, corner)| {
            let polygon = mesh.polygon(*face);
            polygon.normal() * polygon.angle(*corner)
        })
        .sum();
    sum.normalize_or_zero()
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;
    use crate::mesh::testing::{cube, grid};

    fn move_all(mesh: &mut EditMesh, matrix: Affine3A) {
        for vertex in mesh.vertices.values_mut() {
            vertex.position = matrix.transform_point3(vertex.position);
        }
    }

    #[test]
    fn the_normals_of_a_shape_that_turns_turn_with_it() {
        let mut mesh = cube();
        let keeper = NormalKeeper::new(&mesh, &mesh.vertices.keys().collect());
        let turn = Affine3A::from_rotation_x(FRAC_PI_2);
        move_all(&mut mesh, turn);
        keeper.follow(&mut mesh, Some(turn));
        for (key, face) in &mesh.faces {
            let normal = mesh.polygon(key).normal();
            assert!(
                face.corners
                    .iter()
                    .all(|corner| corner.normal.abs_diff_eq(normal, 1e-5))
            );
        }
    }

    #[test]
    fn a_smooth_surface_stays_smooth_where_a_vertex_moves() {
        let (mut mesh, vertices) = grid(2, 2);
        let keeper = NormalKeeper::new(&mesh, &[vertices[4]].into());
        mesh.vertices[vertices[4]].position.z = 0.5;
        keeper.follow(&mut mesh, None);
        let at = |vertex: VertexKey| {
            let corners = mesh.faces.values().flat_map(|face| &face.corners);
            let corners = corners.filter(move |corner| corner.vertex == vertex);
            corners.map(|corner| corner.normal).collect::<Vec<_>>()
        };
        assert!(
            at(vertices[4])
                .iter()
                .all(|normal| normal.abs_diff_eq(Vec3::Z, 1e-5))
        );
        let border = at(vertices[1]);
        assert_eq!(border.len(), 2);
        assert!(border[0].abs_diff_eq(border[1], 1e-5));
        assert!(border[0].y < -0.05, "{border:?}");
    }

    #[test]
    fn a_face_that_had_no_area_is_lit_as_it_looks() {
        let (mut mesh, vertices) = grid(1, 1);
        for corner in mesh.faces.values_mut().flat_map(|face| &mut face.corners) {
            corner.normal = Vec3::ZERO;
        }
        let keeper = NormalKeeper::new(&mesh, &[vertices[0]].into());
        keeper.follow(&mut mesh, None);
        let corners = mesh.faces.values().flat_map(|face| &face.corners);
        assert!(corners.into_iter().all(|corner| corner.normal == Vec3::Z));
    }
}
