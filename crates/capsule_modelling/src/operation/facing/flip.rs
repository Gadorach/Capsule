use crate::mesh::EditMesh;
use crate::mesh::selection::MeshSelection;
use crate::operation::OperationRefusal;

/// Makes the selected faces look the other way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Flip;

impl Flip {
    /// Turns the faces over.
    ///
    /// # Errors
    /// Fails when no face is selected.
    pub fn apply(self, mesh: &mut EditMesh, selection: &MeshSelection) -> Result<(), OperationRefusal> {
        if selection.faces.is_empty() {
            return Err(OperationRefusal::NoFace);
        }
        for face in &selection.faces {
            if let Some(face) = mesh.faces.get_mut(*face) {
                face.flip();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::grid;

    #[test]
    fn a_face_looks_the_other_way() {
        let (mut mesh, _) = grid(1, 1);
        let selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        Flip.apply(&mut mesh, &selection).expect("a face");
        let (key, face) = mesh.faces.iter().next().expect("a face");
        assert_eq!(mesh.polygon(key).normal(), Vec3::NEG_Z);
        assert!(face.corners.iter().all(|corner| corner.normal == Vec3::NEG_Z));
    }
}
