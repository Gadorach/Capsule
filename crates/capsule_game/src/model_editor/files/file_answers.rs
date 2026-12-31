use std::fs;
use std::path::Path;

use capsule_model::interchange::SceneFormat;
use capsule_modelling::exchange::ImportPlace;

use super::OpenedQuestion;
use crate::added_files::PlayerFile;
use crate::editor::{EditorError, read_picture, write_picture};
use crate::model_editor::opened::OpenedModel;

/// Does to the model that is open what the player has chosen a file for, the sides of a picture having at most some number of pixels.
pub fn follow_file(
    question: OpenedQuestion,
    path: &Path,
    opened: &mut OpenedModel,
    longest_side: usize,
) -> Result<(), EditorError> {
    match question {
        OpenedQuestion::Replacement(position) => {
            opened.replace_image(position, read_picture(path, longest_side)?);
        }
        OpenedQuestion::Addition { material } => {
            let name = path.file_stem().map(|name| name.to_string_lossy().into_owned());
            opened.add_image(material, name, read_picture(path, longest_side)?);
        }
        OpenedQuestion::Copy(position) => {
            if let Some(texture) = opened.document().textures.get(position) {
                write_picture(path, &texture.image)?;
            }
        }
        OpenedQuestion::Surfaces(kind) => {
            let scene = PlayerFile::read(path)?.scene()?;
            let (part, joint) = opened.chosen_joint();
            let place = ImportPlace { part, joint };
            let done = opened
                .session
                .perform(|state| state.import_surfaces(&scene, kind, place));
            opened.follow_result(done);
        }
        OpenedQuestion::Movements => {
            let scene = PlayerFile::read(path)?.scene()?;
            let done = opened.session.perform(|state| state.import_movements(&scene));
            if opened.follow_result(done) {
                opened.start_movement();
            }
        }
        OpenedQuestion::Export { .. } => {
            let content = opened.document().write(SceneFormat::of_path(path))?;
            fs::write(path, content).map_err(|source| EditorError::Copy {
                path: path.to_owned(),
                source,
            })?;
        }
    }
    Ok(())
}
