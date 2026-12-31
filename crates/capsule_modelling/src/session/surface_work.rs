use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use capsule_model::material::Material;
use capsule_model::mesh::FaceCulling;

use super::{EditFailure, EditMode, EditState, SeparateKind};
use crate::document::{DocumentMaterial, DocumentSurface};
use crate::mesh::EditMesh;
use crate::mesh::element::FaceKey;
use crate::mesh::selection::{MeshSelection, SelectionMode};
use crate::mesh::topology::face_groups;
use crate::operation::adding::AddShape;
use crate::operation::dressing::AssignWeight;
use crate::operation::{MeshOperation, MoveVertices, OperationRefusal, split_off};
use crate::outline::{NodeSelection, OutlineNode};

/// Changes the whole of the selected surfaces, which stop sharing their vertices with the others.
pub(super) fn change_surfaces(state: &mut EditState, operation: &MeshOperation) -> Result<(), EditFailure> {
    for (part, surfaces) in chosen_surfaces(state)? {
        let operation = operation.seen_from(state.placement(part).inverse());
        change_whole(state, part, &surfaces, &operation)?;
    }
    Ok(())
}

/// Makes a joint carry the whole of the selected surfaces of a part, which are seen as long as it is.
pub(super) fn attach_surfaces(state: &mut EditState, part: usize, joint: u16) -> Result<(), EditFailure> {
    let surfaces = chosen_surfaces(state)?.remove(&part);
    let surfaces = surfaces.ok_or(OperationRefusal::NothingSelected)?;
    let whole = MeshOperation::AssignWeight(AssignWeight { joint, weight: 1.0 });
    change_whole(state, part, &surfaces, &whole)?;
    for surface in surfaces {
        Arc::make_mut(&mut state.document.surfaces[surface]).joint = usize::from(joint);
    }
    Ok(())
}

/// Changes the whole of some surfaces of a part, which stop sharing their vertices with the others.
fn change_whole(
    state: &mut EditState,
    part: usize,
    surfaces: &BTreeSet<usize>,
    operation: &MeshOperation,
) -> Result<(), EditFailure> {
    state.change_geometry(part, |mesh| {
        let faces = faces_of(mesh, surfaces);
        split_off(mesh, &faces);
        let mut selection = MeshSelection::of_faces(mesh, SelectionMode::Faces, faces);
        operation.apply(mesh, &mut selection)?;
        Ok(())
    })
}

/// Adds a copy of the selected surfaces, and chooses it.
pub(super) fn duplicate_surfaces(state: &mut EditState, moved: MoveVertices) -> Result<(), EditFailure> {
    let mut nodes = NodeSelection::default();
    for (part, surfaces) in chosen_surfaces(state)? {
        let copies = add_copies(state, &surfaces);
        let moved = moved.seen_from(state.placement(part).inverse());
        state.change_geometry(part, |mesh| {
            let mut selection =
                MeshSelection::of_faces(mesh, SelectionMode::Faces, faces_of(mesh, &surfaces));
            MeshOperation::Duplicate(crate::operation::building::Duplicate, moved)
                .apply(mesh, &mut selection)?;
            give(mesh, &selection.faces, &copies);
            Ok::<_, EditFailure>(())
        })?;
        for copy in copies.into_values() {
            nodes.add(OutlineNode::Surface(copy));
        }
    }
    state.nodes = nodes;
    Ok(())
}

/// Takes the selected surfaces away.
pub(super) fn delete_surfaces(state: &mut EditState) -> Result<(), EditFailure> {
    for (part, surfaces) in chosen_surfaces(state)? {
        let geometry = state
            .document
            .parts
            .get(part)
            .and_then(|part| part.geometry.clone());
        if let Some(geometry) = geometry {
            let mut mesh = EditMesh::clone(&geometry);
            let faces = faces_of(&mesh, &surfaces);
            split_off(&mut mesh, &faces);
            let vertices: Vec<_> = faces
                .iter()
                .flat_map(|face| mesh.faces[*face].vertices())
                .collect();
            mesh.faces.retain(|face, _| !faces.contains(&face));
            mesh.drop_unused(vertices);
            state.document.keep_geometry(part, Arc::new(mesh));
        }
        for surface in surfaces {
            if let Some(surface) = state.document.surfaces.get_mut(surface) {
                Arc::make_mut(surface).is_removed = true;
            }
        }
    }
    state.nodes = NodeSelection::default();
    Ok(())
}

/// Makes a single surface of those that are selected in the part of the last one, which takes the others.
pub(super) fn join_surfaces(state: &mut EditState) -> Result<(), EditFailure> {
    let active = state.nodes.active();
    let kept = active.and_then(|node| {
        NodeSelection::only(node)
            .surfaces(&state.document)
            .into_iter()
            .next()
    });
    let kept = kept.ok_or(OperationRefusal::NothingSelected)?;
    let part = state.document.surfaces[kept].part;
    let mut others = chosen_surfaces(state)?.remove(&part).unwrap_or_default();
    others.remove(&kept);
    if others.is_empty() {
        return Err(OperationRefusal::NothingSelected.into());
    }
    state.change_geometry(part, |mesh| {
        for face in mesh
            .faces
            .values_mut()
            .filter(|face| others.contains(&face.surface))
        {
            face.surface = kept;
        }
        Ok::<_, EditFailure>(())
    })?;
    for surface in others {
        Arc::make_mut(&mut state.document.surfaces[surface]).is_removed = true;
    }
    state.nodes = NodeSelection::only(OutlineNode::Surface(kept));
    Ok(())
}

/// Makes surfaces of some faces of the part the player works on.
pub(super) fn separate(state: &mut EditState, kind: SeparateKind) -> Result<(), EditFailure> {
    let EditMode::Mesh(work) = &state.mode else {
        return Err(OperationRefusal::NoFace.into());
    };
    let (part, faces) = (work.part, work.selection.faces.clone());
    let geometry = state.document.geometry(part)?;
    let groups: Vec<BTreeSet<FaceKey>> = match kind {
        SeparateKind::Selected => vec![faces],
        SeparateKind::Pieces => {
            let surfaces: BTreeSet<_> = faces.iter().map(|face| geometry.faces[*face].surface).collect();
            let pieces = surfaces.into_iter().flat_map(|surface| {
                let own = faces_of(&geometry, &BTreeSet::from([surface]));
                // The first piece keeps the surface.
                face_groups(&geometry, &own, |_| true).into_iter().skip(1)
            });
            pieces.collect()
        }
    };
    if groups.iter().all(BTreeSet::is_empty) {
        return Err(OperationRefusal::NoFace.into());
    }
    for group in groups {
        let surfaces = group.iter().map(|face| geometry.faces[*face].surface).collect();
        let copies = add_copies(state, &surfaces);
        state.change_geometry(part, |mesh| {
            split_off(mesh, &group);
            give(mesh, &group, &copies);
            Ok::<_, EditFailure>(())
        })?;
    }
    let geometry = state.document.geometry(part)?;
    if let EditMode::Mesh(work) = &mut state.mode {
        work.selection.settle(&geometry);
    }
    Ok(())
}

/// Adds a simple shape to a part, as a surface of its own with a plain material.
pub(super) fn add_surface(state: &mut EditState, part: usize, shape: &AddShape) -> Result<(), EditFailure> {
    let document = &mut state.document;
    let (surface, material) = (document.surfaces.len(), document.materials.len());
    document.materials.push(Arc::new(DocumentMaterial {
        name: None,
        material: Material::default(),
        source: None,
    }));
    document.surfaces.push(Arc::new(DocumentSurface {
        name: None,
        part,
        joint: usize::from(shape.joint),
        material,
        culling: FaceCulling::Back,
        is_removed: false,
    }));
    let shape = AddShape { surface, ..*shape };
    let shape = MeshOperation::AddShape(shape).seen_from(state.placement(part).inverse());
    state.change_geometry(part, |mesh| {
        shape.apply(mesh, &mut MeshSelection::none(SelectionMode::Faces))?;
        Ok::<_, EditFailure>(())
    })?;
    state.nodes = NodeSelection::only(OutlineNode::Surface(surface));
    Ok(())
}

/// The surfaces that are selected, by their parts.
fn chosen_surfaces(state: &EditState) -> Result<BTreeMap<usize, BTreeSet<usize>>, OperationRefusal> {
    let mut parts: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for position in state.nodes.surfaces(&state.document) {
        let surface = state.document.surfaces.get(position);
        if let Some(surface) = surface.filter(|surface| !surface.is_removed) {
            parts.entry(surface.part).or_default().insert(position);
        }
    }
    if parts.is_empty() {
        return Err(OperationRefusal::NothingSelected);
    }
    Ok(parts)
}

/// Adds a surface like each of some others, and tells which one goes with each.
fn add_copies(state: &mut EditState, surfaces: &BTreeSet<usize>) -> BTreeMap<usize, usize> {
    let all = &mut state.document.surfaces;
    let copies = surfaces.iter().filter_map(|surface| {
        let copy = DocumentSurface::clone(all.get(*surface)?);
        all.push(Arc::new(copy));
        Some((*surface, all.len() - 1))
    });
    copies.collect()
}

/// Gives faces to the surfaces that go with their own.
fn give(mesh: &mut EditMesh, faces: &BTreeSet<FaceKey>, surfaces: &BTreeMap<usize, usize>) {
    for face in faces {
        if let Some(face) = mesh.faces.get_mut(*face) {
            face.surface = surfaces.get(&face.surface).copied().unwrap_or(face.surface);
        }
    }
}

/// The faces of some surfaces.
fn faces_of(mesh: &EditMesh, surfaces: &BTreeSet<usize>) -> BTreeSet<FaceKey> {
    let faces = mesh.faces.iter();
    let faces = faces.filter(|(_, face)| surfaces.contains(&face.surface));
    faces.map(|(face, _)| face).collect()
}
