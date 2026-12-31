use std::collections::BTreeMap;

use glam::{Affine3A, Vec3};

use super::OperationRefusal;
use super::support::NormalKeeper;
use crate::mesh::EditMesh;
use crate::mesh::element::VertexKey;
use crate::mesh::selection::MeshSelection;
use crate::transform::{GestureKind, TransformStep};

/// Moves, turns or resizes what is selected.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MoveVertices {
    /// Which of the three it is.
    pub kind: GestureKind,
    /// What happens to it.
    pub step: TransformStep,
    /// How far around it the other vertices follow, less and less, or nothing when they stay.
    pub reach: Option<f32>,
}

impl MoveVertices {
    /// The same move seen from somewhere else, `there` going from here to there.
    #[must_use]
    pub fn seen_from(&self, there: Affine3A) -> Self {
        Self {
            step: self.step.seen_from(there),
            ..*self
        }
    }

    /// Moves the vertices, their faces staying lit as they were.
    ///
    /// # Errors
    /// Fails when nothing is selected.
    pub fn apply(&self, mesh: &mut EditMesh, selection: &MeshSelection) -> Result<(), OperationRefusal> {
        if selection.vertices.is_empty() {
            return Err(OperationRefusal::NothingSelected);
        }
        let shares = self.shares(mesh, selection);
        let moved = shares.keys().copied().collect();
        let keeper = NormalKeeper::new(mesh, &moved);
        let matrix = self.step.matrix();
        for (vertex, share) in &shares {
            if let Some(vertex) = mesh.vertices.get_mut(*vertex) {
                let matrix = if *share < 1.0 {
                    self.step.share(*share)
                } else {
                    matrix
                };
                vertex.position = matrix.transform_point3(vertex.position);
            }
        }
        let is_same = shares.values().all(|share| *share == 1.0);
        keeper.follow(mesh, is_same.then_some(matrix));
        if is_same && is_mirror(matrix) {
            // Faces that are wholly turned inside out go the other way, so that they still look outside.
            for face in mesh.faces.values_mut() {
                if face.vertices().all(|vertex| moved.contains(&vertex)) {
                    face.flip();
                    for corner in &mut face.corners {
                        corner.normal = -corner.normal;
                    }
                }
            }
        }
        Ok(())
    }

    /// The part of the step each vertex goes through.
    fn shares(&self, mesh: &EditMesh, selection: &MeshSelection) -> BTreeMap<VertexKey, f32> {
        let mut shares: BTreeMap<_, _> = selection.vertices.iter().map(|vertex| (*vertex, 1.0)).collect();
        let Some(reach) = self.reach.filter(|reach| *reach > 0.0) else {
            return shares;
        };
        let centres: Vec<Vec3> = selection
            .vertices
            .iter()
            .map(|vertex| mesh.place(*vertex))
            .collect();
        for (key, vertex) in &mesh.vertices {
            if selection.vertices.contains(&key) {
                continue;
            }
            let distances = centres
                .iter()
                .map(|centre| centre.distance_squared(vertex.position));
            let nearest = distances.fold(f32::INFINITY, f32::min).sqrt();
            let near = 1.0 - nearest / reach;
            if near > 0.0 {
                // Goes from 0 to 1 without any corner at either end.
                shares.insert(key, near * near * 2.0_f32.mul_add(-near, 3.0));
            }
        }
        shares
    }
}

/// Whether a transform turns shapes inside out.
fn is_mirror(matrix: Affine3A) -> bool {
    matrix.matrix3.determinant() < 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::{cube, grid};

    #[test]
    fn a_shape_that_is_mirrored_still_looks_outside() {
        let mut mesh = cube();
        let selection = MeshSelection::all(&mesh, SelectionMode::Vertices);
        let mirror = MoveVertices {
            step: TransformStep {
                scale: Vec3::new(-1.0, 1.0, 1.0),
                pivot: Vec3::X * 5.0,
                ..TransformStep::default()
            },
            ..MoveVertices::default()
        };
        mirror.apply(&mut mesh, &selection).expect("a cube");
        for (key, face) in &mesh.faces {
            let polygon = mesh.polygon(key);
            assert!((polygon.centre() - Vec3::X * 10.0).dot(polygon.normal()) > 0.0);
            assert!(
                face.corners
                    .iter()
                    .all(|corner| corner.normal.dot(polygon.normal()) > 0.99)
            );
        }
    }

    #[test]
    fn what_is_near_follows_less_and_less() {
        let (mut mesh, vertices) = grid(4, 1);
        let selection =
            MeshSelection::of_vertices(&mesh, SelectionMode::Vertices, [vertices[0], vertices[5]]);
        let moved = MoveVertices {
            step: TransformStep {
                translation: Vec3::Z,
                ..TransformStep::default()
            },
            reach: Some(3.0),
            ..MoveVertices::default()
        };
        moved.apply(&mut mesh, &selection).expect("some vertices");
        let heights: Vec<_> = vertices[..5].iter().map(|vertex| mesh.place(*vertex).z).collect();
        assert!(
            heights.is_sorted_by(|first, second| first >= second),
            "{heights:?}"
        );
        assert_eq!((heights[0], heights[3], heights[4]), (1.0, 0.0, 0.0));
        assert!(heights[1] > 0.5 && heights[2] < 0.5);
    }
}
