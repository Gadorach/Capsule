use std::collections::{BTreeMap, BTreeSet};

use glam::Vec3;

use super::ExtrudeKind;
use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, EditFace, FaceCorner, FaceKey, VertexKey};
use crate::mesh::selection::MeshSelection;
use crate::mesh::topology::face_groups;
use crate::operation::OperationRefusal;
use crate::operation::support::{RimSide, rim_sides, side_face};

/// Adds faces between what is selected and a copy of it, which is still at the same place.
///
/// Edges without any selected face give faces, and lone vertices give edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Extrude {
    /// What is extruded together.
    pub kind: ExtrudeKind,
    /// The surface of the faces that come from an edge without any face.
    pub surface: usize,
}

impl Extrude {
    /// Extrudes what is selected, and selects the copy.
    ///
    /// # Errors
    /// Fails when nothing is selected.
    pub fn apply(&self, mesh: &mut EditMesh, selection: &mut MeshSelection) -> Result<(), OperationRefusal> {
        if selection.is_empty() {
            return Err(OperationRefusal::NothingSelected);
        }
        let mode = selection.mode();
        if !selection.faces.is_empty() {
            let around = mesh.edges();
            let groups = match self.kind {
                ExtrudeKind::Region => face_groups(mesh, &selection.faces, |_| true),
                ExtrudeKind::EachFace => selection.faces.iter().map(|face| [*face].into()).collect(),
            };
            for group in &groups {
                let is_alone = rim_sides(mesh, group).iter().all(
                    |RimSide {
                         ends: [first, second],
                         ..
                     }| {
                        around
                            .get(&EdgeKey::new(*first, *second))
                            .is_none_or(|faces| faces.len() == 1)
                    },
                );
                extrude_faces(mesh, group, is_alone);
            }
            *selection = MeshSelection::of_faces(mesh, mode, selection.faces.iter().copied());
        } else if !selection.edges.is_empty() {
            let copies = self.extrude_edges(mesh, &selection.edges);
            *selection = MeshSelection::of_edges(mesh, mode, copies);
        } else {
            let copies: Vec<_> = selection
                .vertices
                .iter()
                .map(|vertex| {
                    let copy = mesh.copy_vertex(*vertex);
                    mesh.loose_edges.insert(EdgeKey::new(*vertex, copy));
                    copy
                })
                .collect();
            *selection = MeshSelection::of_vertices(mesh, mode, copies);
        }
        Ok(())
    }

    /// Where what is selected goes once it is extruded: the way its faces look, if there are any.
    #[must_use]
    pub fn direction(mesh: &EditMesh, selection: &MeshSelection) -> Option<Vec3> {
        let faces = selection.faces.iter();
        let sum: Vec3 = faces.map(|face| mesh.polygon(*face).area_vector()).sum();
        sum.try_normalize()
    }

    fn extrude_edges(&self, mesh: &mut EditMesh, edges: &BTreeSet<EdgeKey>) -> Vec<EdgeKey> {
        let around = mesh.edges();
        let ends: BTreeSet<_> = edges.iter().flat_map(|edge| edge.ends()).collect();
        let copies: BTreeMap<_, _> = ends
            .into_iter()
            .map(|vertex| (vertex, mesh.copy_vertex(vertex)))
            .collect();
        for edge in edges {
            let [first, second] = edge.ends();
            let neighbour = around.get(edge).and_then(|faces| faces.first());
            let neighbour = neighbour.and_then(|face| mesh.faces.get(*face));
            // The new face goes along the edge the other way than the one that is already there.
            let [first, second] = match neighbour {
                Some(face) if face.goes(first, second) => [second, first],
                _ => [first, second],
            };
            let corner = |vertex: VertexKey| {
                let own = neighbour.and_then(|face| face.corners.get(face.corner_at(vertex)?));
                unlit(own.map_or_else(|| FaceCorner::new(vertex), FaceCorner::clone))
            };
            let outer = [first, second].map(corner);
            let inner = [0, 1].map(|end| outer[end].at(copies[&outer[end].vertex]));
            let surface = neighbour.map_or(self.surface, |face| face.surface);
            mesh.add_face(side_face(surface, outer, inner));
        }
        edges
            .iter()
            .map(|edge| {
                let [first, second] = edge.ends().map(|end| copies[&end]);
                EdgeKey::new(first, second)
            })
            .collect()
    }
}

/// Extrudes faces together, leaving a copy that looks the other way when nothing else holds to them.
fn extrude_faces(mesh: &mut EditMesh, faces: &BTreeSet<FaceKey>, leaves_copy: bool) {
    let rim = rim_sides(mesh, faces);
    let rim_vertices: BTreeSet<_> = rim.iter().flat_map(|side| side.ends).collect();
    let others = mesh.faces.iter().filter(|(face, _)| !faces.contains(face));
    let others: BTreeSet<_> = others.flat_map(|(_, face)| face.vertices()).collect();
    let own = faces.iter().filter_map(|face| mesh.faces.get(*face));
    let own: BTreeSet<_> = own.flat_map(EditFace::vertices).collect();
    let copies: BTreeMap<_, _> = own
        .into_iter()
        .filter(|vertex| leaves_copy || rim_vertices.contains(vertex) || others.contains(vertex))
        .map(|vertex| (vertex, mesh.copy_vertex(vertex)))
        .collect();
    let sides: Vec<_> = rim
        .iter()
        .map(|side| {
            let face = &mesh.faces[side.face];
            let next = (side.corner + 1) % face.corners.len();
            let outer = [side.corner, next].map(|corner| unlit(face.corners[corner].clone()));
            let inner = [0, 1].map(|end| outer[end].at(copies[&outer[end].vertex]));
            side_face(face.surface, outer, inner)
        })
        .collect();
    for key in faces {
        let Some(face) = mesh.faces.get_mut(*key) else {
            continue;
        };
        let left = leaves_copy.then(|| face.clone());
        for corner in &mut face.corners {
            corner.vertex = copies.get(&corner.vertex).copied().unwrap_or(corner.vertex);
        }
        if let Some(mut left) = left {
            left.flip();
            mesh.add_face(left);
        }
    }
    for side in sides {
        mesh.add_face(side);
    }
}

/// A corner that is lit as its face looks once this face has an area.
fn unlit(corner: FaceCorner) -> FaceCorner {
    FaceCorner {
        normal: Vec3::ZERO,
        ..corner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::{cube, grid};

    /// The volume a closed shape holds.
    fn volume(mesh: &EditMesh) -> f32 {
        let faces = mesh.faces.keys().map(|face| mesh.polygon(face));
        faces
            .map(|face| face.centre().dot(face.area_vector()) / 3.0)
            .sum()
    }

    fn raise(mesh: &mut EditMesh, selection: &MeshSelection, by: Vec3) {
        for vertex in &selection.vertices {
            mesh.vertices[*vertex].position += by;
        }
    }

    #[test]
    fn a_face_of_a_cube_is_extruded_into_a_longer_box() {
        let mut mesh = cube();
        let top = mesh
            .faces
            .keys()
            .find(|face| mesh.polygon(*face).normal() == Vec3::Y);
        let mut selection = MeshSelection::of_faces(&mesh, SelectionMode::Faces, top);
        assert_eq!(Extrude::direction(&mesh, &selection), Some(Vec3::Y));
        Extrude::default()
            .apply(&mut mesh, &mut selection)
            .expect("an extrusion");
        raise(&mut mesh, &selection, Vec3::Y);
        assert_eq!((mesh.faces.len(), mesh.vertices.len()), (10, 12));
        assert!(mesh.edges().values().all(|faces| faces.len() == 2));
        assert!((volume(&mesh) - 12.0).abs() < 1e-4);
        assert!(mesh.is_sound());
    }

    #[test]
    fn a_sheet_that_nothing_holds_is_extruded_into_a_closed_box() {
        let (mut mesh, _) = grid(2, 2);
        let mut selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        Extrude::default()
            .apply(&mut mesh, &mut selection)
            .expect("an extrusion");
        raise(&mut mesh, &selection, Vec3::Z * 0.5);
        assert!(mesh.edges().values().all(|faces| faces.len() == 2));
        assert!((volume(&mesh) - 2.0).abs() < 1e-5);
    }

    #[test]
    fn each_face_is_extruded_for_itself() {
        let (mut mesh, _) = grid(2, 1);
        let mut selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        let extrude = Extrude {
            kind: ExtrudeKind::EachFace,
            surface: 0,
        };
        extrude.apply(&mut mesh, &mut selection).expect("an extrusion");
        assert_eq!(selection.vertices.len(), 8);
        assert!(mesh.is_sound());
    }

    #[test]
    fn an_edge_gives_a_face_that_looks_as_its_neighbour() {
        let (mut mesh, vertices) = grid(1, 1);
        let edge = EdgeKey::new(vertices[1], vertices[3]);
        let mut selection = MeshSelection::of_edges(&mesh, SelectionMode::Edges, [edge]);
        Extrude::default()
            .apply(&mut mesh, &mut selection)
            .expect("an extrusion");
        raise(&mut mesh, &selection, Vec3::X);
        assert_eq!(mesh.faces.len(), 2);
        assert!(
            mesh.faces
                .keys()
                .all(|face| mesh.polygon(face).normal() == Vec3::Z)
        );
    }

    #[test]
    fn a_vertex_gives_an_edge() {
        let (mut mesh, vertices) = grid(1, 1);
        let mut selection = MeshSelection::of_vertices(&mesh, SelectionMode::Vertices, [vertices[0]]);
        Extrude::default()
            .apply(&mut mesh, &mut selection)
            .expect("an extrusion");
        assert_eq!((mesh.loose_edges.len(), selection.vertices.len()), (1, 1));
        let mut nothing = MeshSelection::default();
        let refused = Extrude::default().apply(&mut mesh, &mut nothing);
        assert_eq!(refused, Err(OperationRefusal::NothingSelected));
    }
}
