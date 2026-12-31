use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use capsule_model::edit::{
    AddedSurface, Fingerprint, ModelEdit, ModelEditError, ModelGeometry, SurfaceEdit, SurfaceLookEdit,
};
use capsule_model::mesh::Mesh;

use crate::document::model_document::surface as file_surface;
use crate::document::{DocumentSurface, ModelDocument};
use crate::mesh::EditMesh;
use crate::mesh::exchange::OpenedSurface;

impl ModelDocument {
    /// Changes the surfaces of a model that has just been opened, its joints being changed already.
    pub(super) fn resume_surfaces(&mut self, edit: &ModelEdit) -> Result<(), ModelEditError> {
        for (surface, look) in &edit.surfaces {
            if let Some(surface) = self.surfaces.get_mut(*surface) {
                *surface = Arc::new(changed(surface, look));
            }
        }
        let first_added = self.surfaces.len();
        let added = edit.added.iter().map(|added| DocumentSurface {
            name: added.name.clone(),
            part: added.part,
            joint: added.joint,
            material: added.material,
            culling: added.culling,
            is_removed: false,
        });
        self.surfaces.extend(added.map(Arc::new));
        let mut edits: BTreeMap<usize, &SurfaceEdit> = edit
            .geometry
            .surfaces
            .iter()
            .map(|(surface, edit)| (*surface, edit))
            .collect();
        edits.extend((first_added..).zip(&edit.geometry.added));
        let parts = edits
            .keys()
            .filter_map(|surface| Some(self.surfaces.get(*surface)?.part));
        for part in parts.collect::<BTreeSet<_>>() {
            let geometry = self.opened(part, &edits)?;
            self.keep_geometry(part, Arc::new(geometry));
        }
        Ok(())
    }

    /// The geometry of a part whose surfaces have already been changed.
    fn opened(&self, part: usize, edits: &BTreeMap<usize, &SurfaceEdit>) -> Result<EditMesh, ModelEditError> {
        let (empty, still) = (Mesh::default(), SurfaceEdit::default());
        let surfaces = self.surfaces_of(part).map(|(surface, _)| OpenedSurface {
            surface,
            source: self.source(surface, &empty),
            edit: edits.get(&surface).copied().unwrap_or(&still),
        });
        let surfaces: Vec<_> = surfaces.collect();
        // What does not fit is told with the surface it is about.
        for opened in &surfaces {
            opened
                .edit
                .apply(&opened.source)
                .map_err(|source| ModelEditError::Surface {
                    surface: opened.surface,
                    source,
                })?;
        }
        let first = surfaces.first().map_or(0, |opened| opened.surface);
        EditMesh::open(&surfaces).map_err(|source| ModelEditError::Surface {
            surface: first,
            source,
        })
    }

    /// Tells what has been changed in the surfaces since the file.
    ///
    /// Surfaces that have been added and taken away since are left out.
    pub(super) fn tell_surfaces(&self, changes: &mut ModelEdit) {
        let meshes = &self.base.model.meshes;
        for (position, surface) in self.surfaces.iter().enumerate() {
            let geometry = self.surface_edit(position).filter(|edit| !edit.is_none());
            let Some(mesh) = meshes.get(position) else {
                if !surface.is_removed {
                    changes.added.push(AddedSurface {
                        name: surface.name.clone(),
                        part: surface.part,
                        joint: surface.joint,
                        material: surface.material,
                        culling: surface.culling,
                    });
                    changes.geometry.added.push(geometry.unwrap_or_default());
                }
                continue;
            };
            let look = difference(&file_surface(mesh, &self.base.pieces), surface);
            if !look.is_none() {
                changes.surfaces.insert(position, look);
            }
            if let Some(geometry) = geometry {
                changes.geometry.surfaces.insert(position, geometry);
            }
        }
        let used = used_surfaces(&changes.geometry);
        let used = used.into_iter().chain(changes.surfaces.keys().copied());
        changes.made_on = used
            .filter_map(|surface| Some((surface, Fingerprint::of(meshes.get(surface)?))))
            .collect();
    }
}

/// The surfaces of the file that some changes are about, or that they take vertices from.
fn used_surfaces(geometry: &ModelGeometry) -> BTreeSet<usize> {
    let edits = geometry.surfaces.values().chain(&geometry.added);
    let vertices = edits.flat_map(|edit| &edit.added);
    let sources = vertices.flat_map(|vertex| &vertex.sources);
    let sources = sources.map(|(source, _)| source.surface as usize);
    sources.chain(geometry.surfaces.keys().copied()).collect()
}

/// What goes from a surface of the file to what it is now.
fn difference(file: &DocumentSurface, now: &DocumentSurface) -> SurfaceLookEdit {
    SurfaceLookEdit {
        name: now.name.clone(),
        joint: (file.joint != now.joint).then_some(now.joint),
        material: (file.material != now.material).then_some(now.material),
        culling: (file.culling != now.culling).then_some(now.culling),
        is_removed: now.is_removed,
    }
}

/// A surface of the file once it has changed.
fn changed(surface: &DocumentSurface, look: &SurfaceLookEdit) -> DocumentSurface {
    DocumentSurface {
        name: look.name.clone(),
        part: surface.part,
        joint: look.joint.unwrap_or(surface.joint),
        material: look.material.unwrap_or(surface.material),
        culling: look.culling.unwrap_or(surface.culling),
        is_removed: look.is_removed,
    }
}
