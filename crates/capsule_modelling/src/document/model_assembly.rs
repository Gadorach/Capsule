use std::sync::Arc;

use capsule_model::edit::{SurfaceEdit, SurfaceEditError, SurfaceSource};
use capsule_model::mesh::Mesh;

use super::{DocumentPart, DocumentSurface, ModelDocument};
use crate::mesh::EditMesh;
use crate::mesh::exchange::{OpenedSurface, surface_changes};

/// The surfaces of a document as the game draws them.
#[derive(Debug, Clone, Default)]
pub struct ModelAssembly {
    /// The surfaces, in the order of the document, those that have been taken away having no vertex.
    pub meshes: Vec<Arc<Mesh>>,
    /// What they have been made from.
    parts: Vec<Arc<DocumentPart>>,
    surfaces: Vec<Arc<DocumentSurface>>,
}

impl ModelAssembly {
    /// Makes again what has changed since the last time, and tells which surfaces have.
    ///
    /// # Errors
    /// Fails when the geometry of a part does not fit its file.
    pub fn follow(&mut self, document: &ModelDocument) -> Result<Vec<usize>, SurfaceEditError> {
        let is_same_part = |part: usize| {
            let (old, new) = (self.parts.get(part), document.parts.get(part));
            old.zip(new).is_some_and(|(old, new)| {
                old.joints.len() == new.joints.len()
                    && match (&old.geometry, &new.geometry) {
                        (Some(old), Some(new)) => Arc::ptr_eq(old, new),
                        (None, None) => true,
                        (Some(_), None) | (None, Some(_)) => false,
                    }
            })
        };
        // A joint that is added to a part changes the position of all those of the parts that follow.
        let first_changed = (0..document.parts.len()).find(|part| {
            let joints = |parts: &[Arc<DocumentPart>]| parts.get(*part).map(|part| part.joints.len());
            joints(&self.parts) != joints(&document.parts)
        });
        let mut changed = Vec::new();
        for (position, surface) in document.surfaces.iter().enumerate() {
            let old = self.surfaces.get(position);
            let is_same = old.is_some_and(|old| Arc::ptr_eq(old, surface) || old == surface)
                && is_same_part(surface.part)
                && first_changed.is_none_or(|part| surface.part <= part);
            if !is_same {
                changed.push(position);
            }
        }
        for position in &changed {
            let mesh = Arc::new(document.mesh(*position)?);
            if let Some(place) = self.meshes.get_mut(*position) {
                *place = mesh;
            } else {
                self.meshes.push(mesh);
            }
        }
        self.meshes.truncate(document.surfaces.len());
        self.parts.clone_from(&document.parts);
        self.surfaces.clone_from(&document.surfaces);
        Ok(changed)
    }
}

impl ModelDocument {
    /// The geometry of a part, which is made from its file while nothing has changed it.
    ///
    /// # Errors
    /// Fails when the changes of the surfaces do not fit their file, which they always do when they come from it.
    pub fn geometry(&self, part: usize) -> Result<Arc<EditMesh>, SurfaceEditError> {
        if let Some(geometry) = self.parts.get(part).and_then(|part| part.geometry.clone()) {
            return Ok(geometry);
        }
        let (empty, still) = (Mesh::default(), SurfaceEdit::default());
        let surfaces = self.surfaces_of(part).map(|(surface, _)| OpenedSurface {
            surface,
            source: self.source(surface, &empty),
            edit: &still,
        });
        let surfaces: Vec<_> = surfaces.collect();
        EditMesh::open(&surfaces).map(Arc::new)
    }

    /// What the changes of a surface start from, which is `empty` when the file does not have it.
    pub(super) fn source<'a>(&'a self, surface: usize, empty: &'a Mesh) -> SurfaceSource<'a> {
        let part = self.surfaces.get(surface).map_or(0, |surface| surface.part);
        let meshes = &self.base.model.meshes;
        SurfaceSource {
            mesh: meshes.get(surface).unwrap_or(empty),
            meshes,
            first_joint: self.file_first_joint(part),
        }
    }

    /// What has been changed in the triangles of a surface that is still there, unless its part has never been opened.
    pub(super) fn surface_edit(&self, surface: usize) -> Option<SurfaceEdit> {
        let own = self.surfaces.get(surface).filter(|surface| !surface.is_removed)?;
        let geometry = self.parts.get(own.part)?.geometry.as_ref()?;
        let empty = Mesh::default();
        Some(surface_changes(geometry, surface, &self.source(surface, &empty)))
    }

    /// Gives a part its geometry.
    pub fn keep_geometry(&mut self, part: usize, geometry: Arc<EditMesh>) {
        if let Some(part) = self.parts.get_mut(part) {
            Arc::make_mut(part).geometry = Some(geometry);
        }
    }

    /// Position of the first joint of a part among those of the whole model.
    #[must_use]
    pub fn first_joint(&self, part: usize) -> usize {
        self.parts.iter().take(part).map(|part| part.joints.len()).sum()
    }

    /// A surface as the game draws it, without any vertex once it has been taken away.
    ///
    /// # Errors
    /// Fails when the geometry of its part does not fit its file.
    pub fn mesh(&self, surface: usize) -> Result<Mesh, SurfaceEditError> {
        let Some(own) = self.surfaces.get(surface) else {
            return Ok(Mesh::default());
        };
        let first_joint = self.first_joint(own.part);
        let file_first_joint = self.file_first_joint(own.part);
        let empty = Mesh::default();
        let source = self.source(surface, &empty);
        let mut mesh = match self.surface_edit(surface) {
            Some(edit) => edit.apply(&source)?,
            None if own.is_removed => Mesh::default(),
            None => source.mesh.clone(),
        };
        mesh.part = own.part;
        mesh.joint = first_joint + own.joint;
        mesh.material = own.material;
        mesh.culling = own.culling;
        if first_joint != file_first_joint {
            for joint in mesh.vertices.iter_mut().flat_map(|vertex| &mut vertex.joints) {
                let moved = (usize::from(*joint) + first_joint).saturating_sub(file_first_joint);
                *joint = u16::try_from(moved).unwrap_or(u16::MAX);
            }
        }
        Ok(mesh)
    }

    /// Position of the first joint of a part among those of the file, 0 when the file does not have it.
    pub(crate) fn file_first_joint(&self, part: usize) -> usize {
        self.base.pieces.get(part).map_or(0, |piece| piece.first_joint)
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::document::testing::two_parts;

    #[test]
    fn a_model_that_has_not_changed_is_the_one_of_its_file() {
        let mut document = two_parts();
        let mut assembly = ModelAssembly::default();
        assert_eq!(assembly.follow(&document), Ok(vec![0, 1, 2]));
        assert_eq!(assembly.follow(&document), Ok(vec![]));
        for part in 0..2 {
            let geometry = document.geometry(part).expect("the file");
            document.keep_geometry(part, geometry);
        }
        assert_eq!(assembly.follow(&document), Ok(vec![0, 1, 2]));
        for (mesh, file) in assembly.meshes.iter().zip(&document.base.model.meshes) {
            assert_eq!(**mesh, *file);
        }
    }

    #[test]
    fn only_what_has_changed_is_made_again() {
        let mut document = two_parts();
        let mut assembly = ModelAssembly::default();
        assembly.follow(&document).expect("the file");
        let mut geometry = EditMesh::clone(&document.geometry(1).expect("the file"));
        for vertex in geometry.vertices.values_mut() {
            vertex.position += Vec3::Z;
        }
        document.keep_geometry(1, Arc::new(geometry));
        assert_eq!(assembly.follow(&document), Ok(vec![2]));
        assert!(
            assembly.meshes[2]
                .vertices
                .iter()
                .all(|vertex| vertex.position.z == 1.0)
        );
        assert_eq!(assembly.meshes[2].vertices[0].joints[0], 3);
        Arc::make_mut(&mut document.surfaces[0]).is_removed = true;
        assert_eq!(assembly.follow(&document), Ok(vec![0]));
        assert!(assembly.meshes[0].indices.is_empty());
    }

    #[test]
    fn a_joint_that_is_added_moves_those_of_the_next_part() {
        let mut document = two_parts();
        let mut assembly = ModelAssembly::default();
        assembly.follow(&document).expect("the file");
        let part = Arc::make_mut(&mut document.parts[0]);
        part.joints.push(part.joints[1].clone());
        assembly.follow(&document).expect("the file");
        assert_eq!(assembly.meshes[1].joint, 1);
        assert_eq!(
            (assembly.meshes[2].joint, assembly.meshes[2].vertices[0].joints[0]),
            (4, 4)
        );
    }
}
