use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use capsule_model::edit::{SurfaceEdit, SurfaceSource};
use capsule_model::interchange::NamedScene;
use capsule_model::mesh::{CORNERS_PER_TRIANGLE, FaceCulling, Mesh};

use super::known_names::KnownNames;
use super::material_import::MaterialImport;
use super::surface_finder::SurfaceFinder;
use super::{ImportKind, ImportPlace};
use crate::document::{DocumentSurface, ModelDocument};
use crate::mesh::EditMesh;
use crate::mesh::element::{CornerOrigin, EditFace};
use crate::mesh::exchange::OpenedSurface;
use crate::operation::OperationRefusal;
use crate::outline::{NodeSelection, OutlineNode};
use crate::session::{EditFailure, EditMode, EditState};

/// A surface of a file that goes to a part of the model.
#[derive(Debug)]
struct ComingSurface {
    /// The surface of the model it is now.
    surface: usize,
    /// Its triangles, whose joints are given by their positions in the part.
    mesh: Mesh,
}

impl EditState {
    /// Gives the model the surfaces of a file, and chooses them.
    ///
    /// They follow the joints that have the names of their own ones.
    /// Their materials are those of the model that have the same names, and are added when there is none.
    ///
    /// # Errors
    /// Fails when the file has no surface.
    pub fn import_surfaces(
        &mut self,
        file: &NamedScene,
        kind: ImportKind,
        place: ImportPlace,
    ) -> Result<(), EditFailure> {
        let known = KnownNames::of(&self.document);
        let document = &mut self.document;
        let mut materials = MaterialImport::new(file, &known, kind, document);
        let mut parts: BTreeMap<usize, Vec<ComingSurface>> = BTreeMap::new();
        let mut nodes = NodeSelection::default();
        let mut taken = BTreeSet::new();
        for (position, mesh) in file.scene.model.meshes.iter().enumerate() {
            if mesh.indices.is_empty() {
                continue;
            }
            let (part, joint) = holder(document, file, &known, mesh, place);
            let mut mesh = carried(file, &known, mesh, ImportPlace { part, joint });
            let name = file.names.surfaces.get(position).filter(|name| !name.is_empty());
            let same = name.and_then(|name| known.surface(name));
            let same = same.filter(|own| document.surfaces[*own].part == part && !taken.contains(own));
            let material = materials.place(document, mesh.material);
            let surface = match same.filter(|_| kind == ImportKind::Replacement) {
                Some(own) => {
                    let hides_front = |culling| culling == FaceCulling::Front;
                    if hides_front(document.surfaces[own].culling) != hides_front(mesh.culling) {
                        // The surface keeps the side that it hides.
                        for [_, second, third] in mesh.indices.as_chunks_mut::<CORNERS_PER_TRIANGLE>().0 {
                            std::mem::swap(second, third);
                        }
                    }
                    if document.surfaces[own].material != material {
                        Arc::make_mut(&mut document.surfaces[own]).material = material;
                    }
                    own
                }
                None => {
                    document.surfaces.push(Arc::new(DocumentSurface {
                        name: name.filter(|_| same.is_none()).cloned(),
                        part,
                        joint,
                        material,
                        culling: mesh.culling,
                        is_removed: false,
                    }));
                    document.surfaces.len() - 1
                }
            };
            taken.insert(surface);
            nodes.add(OutlineNode::Surface(surface));
            parts
                .entry(part)
                .or_default()
                .push(ComingSurface { surface, mesh });
        }
        if parts.is_empty() {
            return Err(OperationRefusal::EmptyFile.into());
        }
        for (part, surfaces) in parts {
            let mut geometry = EditMesh::clone(&*document.geometry(part)?);
            if kind == ImportKind::Replacement {
                clear(document, part, &mut geometry, &surfaces);
            }
            let coming = opened(document, &surfaces)?;
            join(&mut geometry, coming);
            document.keep_geometry(part, Arc::new(geometry));
        }
        self.nodes = nodes;
        self.mode = EditMode::Objects;
        Ok(())
    }
}

/// The part and the joint of the model that a surface of a file goes to: those that move the most of it.
///
/// The programs can tie a surface to all the joints of the file, whichever ones move it.
fn holder(
    document: &ModelDocument,
    file: &NamedScene,
    known: &KnownNames,
    mesh: &Mesh,
    place: ImportPlace,
) -> (usize, usize) {
    let mut shares: BTreeMap<u16, f32> = BTreeMap::new();
    for vertex in &mesh.vertices {
        for (joint, weight) in vertex.joints.iter().zip(vertex.weights) {
            *shares.entry(*joint).or_default() += weight;
        }
    }
    shares.retain(|_, share| *share > 0.0);
    let mut parts: BTreeMap<usize, (f32, BTreeSet<usize>)> = BTreeMap::new();
    for (joint, share) in shares {
        if let Some((part, joint)) = known.carrier(file, usize::from(joint)) {
            let (total, joints) = parts.entry(part).or_default();
            *total += share;
            joints.insert(joint);
        }
    }
    let own = known.carrier(file, mesh.joint);
    let most = parts
        .into_iter()
        .max_by(|(_, (first, _)), (_, (second, _))| first.total_cmp(second));
    let found = most.and_then(|(part, (_, joints))| {
        // What several joints move stays on the one it is tied to, or on the one the nearest to the top.
        let tied = own.filter(|(own, _)| *own == part && joints.len() > 1);
        Some((part, tied.map_or(*joints.first()?, |(_, joint)| joint)))
    });
    let part = place.part.min(document.parts.len().saturating_sub(1));
    found.or(own).unwrap_or((part, place.joint))
}

/// A surface whose joints are those of a part of the model, `place` being where the others lead.
fn carried(file: &NamedScene, known: &KnownNames, mesh: &Mesh, place: ImportPlace) -> Mesh {
    let mut joints: BTreeMap<u16, u16> = BTreeMap::new();
    let mut mesh = mesh.clone();
    for joint in mesh.vertices.iter_mut().flat_map(|vertex| &mut vertex.joints) {
        *joint = *joints.entry(*joint).or_insert_with(|| {
            let own = known.carrier(file, usize::from(*joint));
            let own = own.filter(|(part, _)| *part == place.part);
            u16::try_from(own.map_or(place.joint, |(_, joint)| joint)).unwrap_or_default()
        });
    }
    mesh
}

/// Takes the surfaces of a part away, those that others change being only emptied.
fn clear(document: &mut ModelDocument, part: usize, geometry: &mut EditMesh, coming: &[ComingSurface]) {
    let changed: BTreeSet<_> = coming.iter().map(|coming| coming.surface).collect();
    for (position, surface) in document.surfaces.iter_mut().enumerate() {
        if surface.part == part && !surface.is_removed && !changed.contains(&position) {
            Arc::make_mut(surface).is_removed = true;
        }
    }
    geometry.faces.clear();
    geometry.loose_edges.clear();
    geometry.vertices.clear();
}

/// The geometry of surfaces of a file, whose corners are those of the model wherever they have not changed.
fn opened(document: &ModelDocument, surfaces: &[ComingSurface]) -> Result<EditMesh, EditFailure> {
    let still = SurfaceEdit::default();
    let opened: Vec<_> = surfaces
        .iter()
        .map(|coming| OpenedSurface {
            surface: coming.surface,
            source: SurfaceSource {
                mesh: &coming.mesh,
                meshes: &[],
                first_joint: 0,
            },
            edit: &still,
        })
        .collect();
    let mut geometry = EditMesh::open(&opened)?;
    let first_joints = document.base.pieces.iter().map(|piece| piece.first_joint);
    let first_joints: Vec<_> = first_joints.collect();
    let mut sizes: BTreeMap<usize, f32> = BTreeMap::new();
    for mesh in &document.base.model.meshes {
        let places = mesh
            .vertices
            .iter()
            .map(|vertex| vertex.position.abs().max_element());
        let size = sizes.entry(mesh.part).or_default();
        *size = places.fold(*size, f32::max);
    }
    let mut finders = BTreeMap::new();
    for coming in surfaces {
        if let Some(mesh) = document.base.model.meshes.get(coming.surface) {
            let first_joint = first_joints.get(mesh.part).copied().unwrap_or_default();
            finders.insert(
                coming.surface,
                SurfaceFinder::new(coming.surface, mesh, first_joint, sizes[&mesh.part]),
            );
        }
    }
    let EditMesh { vertices, faces, .. } = &mut geometry;
    for face in faces.values_mut() {
        match finders.get_mut(&face.surface) {
            Some(finder) => finder.restore(vertices, face),
            None => {
                for corner in &mut face.corners {
                    corner.origin = CornerOrigin::Own;
                }
            }
        }
    }
    for finder in finders.values() {
        finder.add_unseen(&mut geometry);
    }
    Ok(geometry)
}

/// Puts all of a geometry in another one.
fn join(geometry: &mut EditMesh, other: EditMesh) {
    let vertices = other.vertices.iter();
    let vertices: BTreeMap<_, _> = vertices
        .map(|(key, vertex)| (key, geometry.vertices.insert(*vertex)))
        .collect();
    for (_, mut face) in other.faces {
        for corner in &mut face.corners {
            corner.vertex = vertices[&corner.vertex];
        }
        let EditFace { surface, corners } = face;
        geometry.add_face(EditFace { surface, corners });
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::interchange::SceneFormat;
    use capsule_model::material::TextureLayer;
    use capsule_model::mesh::Vertex;
    use capsule_model::scene::SceneFile;
    use capsule_model::source::SourceFile;
    use capsule_model::texture::TextureImage;
    use glam::Vec3;

    use super::*;
    use crate::document::testing::two_parts;

    /// A model as a modelling program gives it back.
    fn returned(document: &ModelDocument) -> NamedScene {
        let file = document.write(SceneFormat::Glb).expect("a file");
        NamedScene::read(&SourceFile::alone(&file)).expect("a valid file")
    }

    fn import(state: &mut EditState, file: &NamedScene, kind: ImportKind) {
        let place = ImportPlace::default();
        state.import_surfaces(file, kind, place).expect("surfaces");
    }

    #[test]
    fn a_model_that_comes_back_as_it_left_has_no_change() {
        let mut state = EditState {
            document: two_parts(),
            ..EditState::default()
        };
        let file = returned(&state.document);
        import(&mut state, &file, ImportKind::Replacement);
        assert!(
            state.document.changes().is_none(),
            "{:?}",
            state.document.changes()
        );
        assert_eq!(state.nodes.surfaces(&state.document).len(), 3);
    }

    #[test]
    fn a_triangle_that_shows_nothing_stays_without_being_in_the_file() {
        let mut scene = SceneFile::clone(&two_parts().base);
        let mesh = &mut scene.model.meshes[0];
        let places = [
            (0.0, 0.0),
            (1.0, 0.0),
            (2.0, 0.0),
            (0.0, 1.0),
            (2.0, 1.0),
            (3.0, 0.0),
            (4.0, 0.0),
        ];
        let corner = mesh.vertices[0];
        mesh.vertices = places
            .map(|(x, y)| Vertex {
                position: Vec3::new(x, y, 0.0),
                ..corner
            })
            .into();
        mesh.indices = vec![0, 3, 1, 1, 4, 2, 0, 1, 2, 2, 5, 6];
        let mut state = EditState {
            document: ModelDocument::open(scene, Vec::new()),
            ..EditState::default()
        };
        let mut file = returned(&state.document);
        assert_eq!(file.scene.model.meshes[0].indices.len(), 6);
        import(&mut state, &file, ImportKind::Replacement);
        assert!(state.document.changes().is_none());
        // One of its corners has moved.
        let vertices = &mut file.scene.model.meshes[0].vertices;
        let last = vertices.iter_mut().find(|vertex| vertex.position.x == 2.0);
        last.expect("a corner").position.z = 1.0;
        import(&mut state, &file, ImportKind::Replacement);
        let removed = &state.document.changes().geometry.surfaces[&0].removed;
        assert!(removed.contains(&2), "{removed:?}");
    }

    #[test]
    fn a_surface_goes_to_the_part_of_the_joints_that_move_it() {
        let mut state = EditState {
            document: two_parts(),
            ..EditState::default()
        };
        let mut file = returned(&state.document);
        // The other program has tied all of it to the first joint of the file.
        for mesh in &mut file.scene.model.meshes {
            mesh.joint = 0;
        }
        import(&mut state, &file, ImportKind::Replacement);
        assert!(state.document.changes().is_none());
        import(&mut state, &file, ImportKind::Addition);
        let added = state.document.surfaces[3..].iter();
        let places: Vec<_> = added.map(|surface| (surface.part, surface.joint)).collect();
        let own = state.document.surfaces[..3].iter();
        let own: Vec<_> = own.map(|surface| (surface.part, surface.joint)).collect();
        assert_eq!(places, own);
    }

    #[test]
    fn only_what_another_program_has_changed_is_kept() {
        let mut state = EditState {
            document: two_parts(),
            ..EditState::default()
        };
        let mut file = returned(&state.document);
        file.scene.model.meshes.remove(1);
        file.names.surfaces.remove(1);
        file.scene.model.meshes[0].vertices[0].position = Vec3::new(-1.0, -1.0, 2.0);
        import(&mut state, &file, ImportKind::Replacement);
        let changes = state.document.changes();
        assert!(changes.surfaces[&1].is_removed);
        assert_eq!(changes.geometry.surfaces.keys().copied().collect::<Vec<_>>(), [0]);
        let edit = &changes.geometry.surfaces[&0];
        assert_eq!((edit.added.len(), edit.faces.len()), (1, 2));
        assert!(changes.added.is_empty() && changes.look.is_none());
        let mesh = state.document.mesh(0).expect("a surface");
        assert_eq!(mesh.indices.len(), 6);
        assert!(mesh.vertices.iter().any(|vertex| vertex.position.z == 2.0));
    }

    #[test]
    fn a_material_takes_the_colour_and_the_image_of_the_file_that_replaces_it() {
        let mut state = EditState {
            document: two_parts(),
            ..EditState::default()
        };
        let mut file = returned(&state.document);
        let picture = TextureImage::new(1, 1, vec![9, 8, 7, 255]);
        file.scene.model.textures = vec![picture.clone()];
        file.names.textures = vec!["skin".to_owned()];
        let material = &mut file.scene.model.materials[0];
        material.diffuse = Vec3::X;
        material.layers = vec![TextureLayer::showing(0)];
        import(&mut state, &file, ImportKind::Addition);
        assert_eq!(state.document.materials, two_parts().materials);
        import(&mut state, &file, ImportKind::Replacement);
        let document = &state.document;
        assert_eq!((document.materials.len(), document.textures.len()), (1, 1));
        assert_eq!(document.materials[0].material.diffuse, Vec3::X);
        assert_eq!(document.materials[0].material.layers, [TextureLayer::showing(0)]);
        assert_eq!(document.textures[0].image, picture);
    }

    #[test]
    fn surfaces_without_known_joints_go_where_they_are_asked() {
        let mut other = returned(&two_parts());
        for name in &mut other.names.joints {
            *name = format!("other {name}");
        }
        other.names.materials = vec!["paint".to_owned()];
        let mut state = EditState {
            document: two_parts(),
            ..EditState::default()
        };
        let place = ImportPlace { part: 1, joint: 1 };
        let imported = state.import_surfaces(&other, ImportKind::Addition, place);
        assert_eq!(imported, Ok(()));
        assert_eq!(state.document.surfaces.len(), 6);
        assert_eq!(state.document.materials.len(), 2);
        for surface in &state.document.surfaces[3..] {
            assert_eq!((surface.part, surface.joint, surface.material), (1, 1, 1));
        }
        let mesh = state.document.mesh(3).expect("a surface");
        assert_eq!((mesh.vertices.len(), mesh.vertices[0].joints[0]), (4, 3));
        let nothing = NamedScene::default();
        let refused = state.import_surfaces(&nothing, ImportKind::Addition, place);
        assert_eq!(refused, Err(OperationRefusal::EmptyFile.into()));
    }
}
