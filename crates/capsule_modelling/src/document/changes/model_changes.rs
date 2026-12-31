use capsule_model::edit::{ModelEdit, ModelEditError};
use capsule_model::scene::SceneFile;

use crate::document::ModelDocument;

impl ModelDocument {
    /// The model that has just been opened with what was changed in it before, so that the work goes on.
    ///
    /// The movements of its body come back with [`Self::resume_clips`].
    ///
    /// # Errors
    /// Fails when the changes were made on another model.
    pub fn resume(&self, edit: &ModelEdit) -> Result<Self, ModelEditError> {
        let mut scene = SceneFile::clone(&self.base);
        edit.apply(&mut scene)?;
        let mut document = self.clone();
        document.resume_joints(&edit.joints, &scene.pieces);
        document.resume_look(&edit.look, &scene.model);
        document.resume_movements(&edit.movements, &scene.pieces);
        document.resume_surfaces(edit)?;
        Ok(document)
    }

    /// What has been changed since the file, but in the movements of its body, which are told by [`Self::clip_changes`].
    #[must_use]
    pub fn changes(&self) -> ModelEdit {
        let mut changes = ModelEdit {
            joints: self.joint_changes(),
            look: self.look_changes(),
            movements: self.movement_changes(),
            ..ModelEdit::default()
        };
        self.tell_surfaces(&mut changes);
        changes
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::scene::SceneFile;
    use glam::Vec3;

    use std::sync::Arc;

    use super::*;
    use crate::document::DocumentSurface;
    use crate::document::testing::two_parts;
    use crate::mesh::EditMesh;

    /// The two parts with a surface taken away, another one raised, and a copy of it added.
    fn changed_parts() -> ModelDocument {
        let mut document = two_parts();
        Arc::make_mut(&mut document.surfaces[0]).is_removed = true;
        let copy = DocumentSurface {
            name: Some("copy".to_owned()),
            ..DocumentSurface::clone(&document.surfaces[2])
        };
        let added = document.surfaces.len();
        document.surfaces.push(Arc::new(copy));
        let mut geometry = EditMesh::clone(&document.geometry(1).expect("the file"));
        for vertex in geometry.vertices.values_mut() {
            vertex.position += Vec3::Z;
        }
        let faces: Vec<_> = geometry.faces.values().cloned().collect();
        for mut face in faces {
            face.surface = added;
            geometry.add_face(face);
        }
        document.keep_geometry(1, Arc::new(geometry));
        document
    }

    #[test]
    fn a_model_that_is_opened_again_is_the_one_that_was_left() {
        let document = changed_parts();
        let changes = document.changes();
        assert_eq!(changes.made_on.len(), 2);
        assert_eq!((changes.surfaces.len(), changes.added.len()), (1, 1));
        let scene = SceneFile::clone(&document.base);
        let opened = ModelDocument::open(scene.clone(), Vec::new());
        let resumed = opened.resume(&changes).expect("the same model");
        assert!(resumed.is_same(&resumed.clone()) && !resumed.is_same(&opened));
        assert_eq!(resumed.changes(), changes);
        let mut game = scene;
        changes.apply(&mut game).expect("the same model");
        assert_eq!(game.model.meshes.len(), document.surfaces.len());
        for (position, mesh) in game.model.meshes.iter().enumerate() {
            assert_eq!(resumed.mesh(position).as_ref(), Ok(mesh));
            assert_eq!(document.mesh(position).as_ref(), Ok(mesh));
        }
    }

    #[test]
    fn what_is_left_alone_changes_nothing() {
        let document = two_parts();
        assert!(document.changes().is_none());
        let mut opened = document.clone();
        assert!(opened.is_same(&document));
        let geometry = opened.geometry(0).expect("the file");
        opened.keep_geometry(0, geometry);
        assert!(opened.changes().is_none());
        assert!(opened.is_same(&document) && document.is_same(&opened));
        assert!(!opened.is_shared_with(&document));
        let mut taken = document.clone();
        Arc::make_mut(&mut taken.surfaces[1]).is_removed = true;
        assert!(!taken.is_same(&document));
    }

    #[test]
    fn another_model_is_refused() {
        let changes = changed_parts().changes();
        let mut scene = SceneFile::clone(&two_parts().base);
        scene.model.meshes[0].indices.pop();
        let refused = ModelDocument::open(scene, Vec::new()).resume(&changes);
        assert_eq!(
            refused.map(|_| ()),
            Err(ModelEditError::OtherSurface { surface: 0 })
        );
    }
}
