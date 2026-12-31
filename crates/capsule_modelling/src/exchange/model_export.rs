use std::collections::BTreeSet;

use capsule_model::interchange::{NamedMovement, SceneExport, SceneFormat};
use capsule_model::scene::SceneFile;

use super::ModelExportError;
use super::names::movement_names;
use crate::document::ModelDocument;

impl ModelDocument {
    /// Writes the model and its movements as a file in one piece.
    ///
    /// # Errors
    /// Fails when the model is too large for the format.
    pub fn write(&self, format: SceneFormat) -> Result<Vec<u8>, ModelExportError> {
        let changes = self.changes();
        let mut scene = SceneFile::clone(&self.base);
        changes.apply(&mut scene)?;
        // What the player has added and taken away since is not in the scene, whose names are those of the same model.
        let start = Self::open(SceneFile::clone(&self.base), self.base_clips.to_vec());
        let kept = start.resume(&changes)?;
        let joints = kept.parts.iter().flat_map(|part| &part.joints).enumerate();
        let removed: BTreeSet<_> = joints
            .filter(|(_, joint)| joint.is_removed)
            .map(|(joint, _)| joint)
            .collect();
        let movements = self.movements.iter().zip(movement_names(&self.movements));
        let movements: Vec<_> = movements
            .filter(|(movement, _)| !movement.is_removed)
            .map(|(movement, name)| NamedMovement {
                name,
                piece: movement.owner.part(),
                animation: &movement.animation,
            })
            .collect();
        let export = SceneExport {
            scene: &scene,
            names: &kept.names(),
            movements: &movements,
            left_out: &removed,
        };
        Ok(export.write(format)?)
    }
}
