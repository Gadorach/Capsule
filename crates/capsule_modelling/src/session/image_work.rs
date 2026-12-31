use super::{EditFailure, EditMode, EditState};
use crate::operation::OperationRefusal;
use crate::operation::dressing::MoveImage;

/// Moves the corners that are selected on the image.
pub(super) fn move_image(state: &mut EditState, moved: MoveImage) -> Result<(), EditFailure> {
    let Some((work, mesh)) = state.mesh() else {
        return Err(OperationRefusal::NoFace.into());
    };
    let (part, corners) = (work.part, work.corners(mesh));
    state.change_geometry(part, |mesh| {
        moved.apply(mesh, &corners)?;
        Ok(())
    })
}

/// Gives the selected faces to a surface of the same part.
pub(super) fn assign(state: &mut EditState, surface: usize) -> Result<(), EditFailure> {
    let EditMode::Mesh(work) = &state.mode else {
        return Err(OperationRefusal::NoFace.into());
    };
    let (part, faces) = (work.part, work.selection.faces.clone());
    let is_of_part = state.document.surfaces_of(part).any(|(own, _)| own == surface);
    if faces.is_empty() || !is_of_part {
        return Err(OperationRefusal::NoFace.into());
    }
    state.change_geometry(part, |mesh| {
        for face in faces {
            if let Some(face) = mesh.faces.get_mut(face) {
                face.surface = surface;
            }
        }
        Ok(())
    })
}
