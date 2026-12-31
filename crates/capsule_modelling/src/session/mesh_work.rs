use std::collections::BTreeSet;

use super::{EditFailure, EditMode, EditState};
use crate::mesh::EditMesh;
use crate::mesh::element::FaceKey;
use crate::mesh::selection::MeshSelection;
use crate::operation::{MeshOperation, OperationRefusal};

/// The geometry the player works on.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeshWork {
    /// The part.
    pub part: usize,
    /// What is selected of its geometry.
    pub selection: MeshSelection,
    /// The corners that are selected on the image, by their faces and their positions in them.
    pub image: BTreeSet<(FaceKey, usize)>,
}

impl MeshWork {
    /// The corners of the selected faces that are selected on the image, or all of them when none is.
    #[must_use]
    pub fn corners(&self, mesh: &EditMesh) -> BTreeSet<(FaceKey, usize)> {
        let faces = self.selection.faces.iter();
        let all = faces.flat_map(|face| {
            let count = mesh.faces.get(*face).map_or(0, |face| face.corners.len());
            (0..count).map(|corner| (*face, corner))
        });
        let all: BTreeSet<_> = all.collect();
        let chosen: BTreeSet<_> = self.image.intersection(&all).copied().collect();
        if chosen.is_empty() { all } else { chosen }
    }
}

/// Changes the geometry that is selected in the part the player works on.
pub(super) fn change_selected(state: &mut EditState, operation: &MeshOperation) -> Result<(), EditFailure> {
    let EditMode::Mesh(work) = &state.mode else {
        return Err(OperationRefusal::NothingSelected.into());
    };
    let mut work = work.clone();
    let operation = operation.seen_from(state.placement(work.part).inverse());
    state.change_geometry(work.part, |mesh| {
        operation.apply(mesh, &mut work.selection)?;
        Ok::<_, EditFailure>(())
    })?;
    state.mode = EditMode::Mesh(work);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::grid;

    #[test]
    fn corners_count_only_on_faces_that_are_selected() {
        let (mesh, _) = grid(2, 1);
        let faces: Vec<_> = mesh.faces.keys().collect();
        let mut work = MeshWork {
            selection: MeshSelection::of_faces(&mesh, SelectionMode::Faces, [faces[0]]),
            ..MeshWork::default()
        };
        assert_eq!(work.corners(&mesh).len(), 4);
        work.image = BTreeSet::from([(faces[0], 2), (faces[1], 1)]);
        assert_eq!(work.corners(&mesh), BTreeSet::from([(faces[0], 2)]));
        work.image = BTreeSet::from([(faces[1], 1)]);
        assert_eq!(work.corners(&mesh).len(), 4);
    }
}
