use super::cut_faces::cut_faces;
use crate::mesh::EditMesh;
use crate::mesh::selection::MeshSelection;
use crate::operation::OperationRefusal;

/// Cuts the selected edges into equal parts, and the faces between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subdivide {
    /// How many times each edge is cut.
    pub cuts: u32,
}

impl Default for Subdivide {
    fn default() -> Self {
        Self { cuts: 1 }
    }
}

impl Subdivide {
    /// Cuts the edges, and selects what they have become with what is between them.
    ///
    /// # Errors
    /// Fails when no edge is selected.
    pub fn apply(self, mesh: &mut EditMesh, selection: &mut MeshSelection) -> Result<(), OperationRefusal> {
        if selection.edges.is_empty() {
            return Err(OperationRefusal::NoEdge);
        }
        let parts = self.cuts + 1;
        let shares: Vec<_> = (1..parts).map(|cut| cut as f32 / parts as f32).collect();
        let cuts = selection
            .edges
            .iter()
            .map(|edge| (*edge, shares.clone()))
            .collect();
        let added = cut_faces(mesh, &cuts);
        let vertices = selection.vertices.iter().copied().chain(added);
        *selection = MeshSelection::of_vertices(mesh, selection.mode(), vertices);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec3};

    use super::*;
    use crate::mesh::element::EdgeKey;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::{cube, grid};

    /// Every place of the image is where it was, and the faces cover the same surface and look the same way.
    fn check(mesh: &EditMesh, area: Vec3) {
        assert!(mesh.is_sound());
        let whole: Vec3 = mesh
            .faces
            .keys()
            .map(|face| mesh.polygon(face).area_vector())
            .sum();
        assert!(whole.abs_diff_eq(area, 1e-4), "{whole}");
        for corner in mesh.faces.values().flat_map(|face| &face.corners) {
            let place = mesh.place(corner.vertex);
            assert!(
                corner
                    .coordinates
                    .abs_diff_eq(Vec2::new(place.x / area.z, place.y), 1e-5)
            );
        }
        assert!(mesh.faces.keys().all(|face| mesh.polygon(face).normal().z > 0.99));
    }

    #[test]
    fn a_square_becomes_smaller_squares() {
        let (mut mesh, _) = grid(2, 1);
        let mut selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        Subdivide { cuts: 2 }
            .apply(&mut mesh, &mut selection)
            .expect("some cuts");
        assert_eq!(
            (mesh.faces.len(), mesh.vertices.len(), selection.faces.len()),
            (18, 28, 18)
        );
        check(&mesh, Vec3::Z * 2.0);
    }

    #[test]
    fn a_triangle_becomes_smaller_triangles() {
        let (mut mesh, vertices) = grid(1, 1);
        let mut face = mesh.faces.values().next().cloned().expect("a face");
        mesh.faces.clear();
        face.corners.retain(|corner| corner.vertex != vertices[1]);
        mesh.add_face(face);
        mesh.drop_unused(vertices);
        let mut selection = MeshSelection::all(&mesh, SelectionMode::Vertices);
        Subdivide { cuts: 3 }
            .apply(&mut mesh, &mut selection)
            .expect("some cuts");
        assert_eq!((mesh.faces.len(), mesh.vertices.len()), (16, 15));
        assert!(
            mesh.faces
                .keys()
                .all(|face| (mesh.polygon(face).area_vector().z - 0.5 / 16.0).abs() < 1e-6)
        );
    }

    #[test]
    fn a_single_edge_cuts_the_faces_on_both_sides() {
        let (mut mesh, vertices) = grid(2, 1);
        let edge = EdgeKey::new(vertices[1], vertices[4]);
        let mut selection = MeshSelection::of_edges(&mesh, SelectionMode::Edges, [edge]);
        Subdivide::default()
            .apply(&mut mesh, &mut selection)
            .expect("a cut");
        assert_eq!(
            (mesh.vertices.len(), mesh.faces.len(), selection.edges.len()),
            (7, 6, 2)
        );
        check(&mesh, Vec3::Z * 2.0);
    }

    #[test]
    fn a_closed_shape_stays_closed() {
        let mut mesh = cube();
        let mut selection = MeshSelection::all(&mesh, SelectionMode::Vertices);
        Subdivide::default()
            .apply(&mut mesh, &mut selection)
            .expect("some cuts");
        assert_eq!((mesh.vertices.len(), mesh.faces.len()), (26, 24));
        assert!(mesh.edges().values().all(|faces| faces.len() == 2));
    }
}
