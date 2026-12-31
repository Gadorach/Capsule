use capsule_model::polygon::face_triangles;

use crate::mesh::EditMesh;
use crate::mesh::element::EditFace;
use crate::mesh::selection::MeshSelection;
use crate::operation::OperationRefusal;

/// Cuts the selected faces into the triangles they are drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Triangulate;

impl Triangulate {
    /// Cuts the faces, and selects their triangles.
    ///
    /// # Errors
    /// Fails when no face is selected.
    pub fn apply(self, mesh: &mut EditMesh, selection: &mut MeshSelection) -> Result<(), OperationRefusal> {
        if selection.faces.is_empty() {
            return Err(OperationRefusal::NoFace);
        }
        let mut triangles = Vec::new();
        for key in &selection.faces {
            let corners = face_triangles(&mesh.polygon(*key));
            let Some(face) = mesh.faces.remove(*key) else {
                continue;
            };
            for triangle in corners {
                triangles.extend(mesh.add_face(EditFace {
                    surface: face.surface,
                    corners: triangle.map(|corner| face.corners[corner].clone()).into(),
                }));
            }
        }
        *selection = MeshSelection::of_faces(mesh, selection.mode(), triangles);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::cube;

    #[test]
    fn every_face_becomes_triangles() {
        let mut mesh = cube();
        let mut selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        Triangulate.apply(&mut mesh, &mut selection).expect("triangles");
        assert_eq!((mesh.faces.len(), selection.faces.len()), (12, 12));
        assert!(mesh.faces.values().all(|face| face.corners.len() == 3));
        assert!(mesh.is_sound());
    }
}
