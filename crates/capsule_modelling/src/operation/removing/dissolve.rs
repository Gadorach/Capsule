use std::collections::{BTreeMap, BTreeSet};

use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, EditFace, FaceKey, VertexKey};
use crate::mesh::selection::{MeshSelection, SelectionMode};
use crate::mesh::topology::face_groups;
use crate::operation::OperationRefusal;
use crate::operation::support::rim_sides;

/// Fewest corners a face can have.
const LEAST_CORNERS: usize = 3;
/// Edges around a vertex that is only on the way from one to the other.
const PASSING: usize = 2;

/// Takes away what is selected without leaving a hole: the faces around it become a single one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dissolve;

impl Dissolve {
    /// Joins the faces around what the mode selects.
    ///
    /// # Errors
    /// Fails when nothing can be joined.
    pub fn apply(self, mesh: &mut EditMesh, selection: &mut MeshSelection) -> Result<(), OperationRefusal> {
        let mode = selection.mode();
        let joined = match mode {
            SelectionMode::Vertices => dissolve_vertices(mesh, &selection.vertices),
            SelectionMode::Edges => dissolve_edges(mesh, &selection.edges),
            SelectionMode::Faces => join(
                mesh,
                face_groups(mesh, &selection.faces, |_| true),
                &BTreeSet::new(),
            ),
        };
        if joined.is_empty() {
            return Err(OperationRefusal::NothingSelected);
        }
        mesh.drop_unused(selection.vertices.iter().copied());
        *selection = match mode {
            SelectionMode::Faces => MeshSelection::of_faces(mesh, mode, joined),
            _ => MeshSelection::none(mode),
        };
        Ok(())
    }
}

fn dissolve_vertices(mesh: &mut EditMesh, vertices: &BTreeSet<VertexKey>) -> Vec<FaceKey> {
    let is_near = |face: &EditFace| face.vertices().any(|vertex| vertices.contains(&vertex));
    let near = mesh.faces.iter().filter(|(_, face)| is_near(face));
    let near = near.map(|(key, _)| key).collect();
    let groups = face_groups(mesh, &near, |edge| {
        edge.ends().iter().any(|end| vertices.contains(end))
    });
    join(mesh, groups, vertices)
}

fn dissolve_edges(mesh: &mut EditMesh, edges: &BTreeSet<EdgeKey>) -> Vec<FaceKey> {
    let is_near = |face: &EditFace| face.edges().any(|edge| edges.contains(&edge));
    let near = mesh.faces.iter().filter(|(_, face)| is_near(face));
    let near = near.map(|(key, _)| key).collect();
    let groups = face_groups(mesh, &near, |edge| edges.contains(&edge));
    let joined = join(mesh, groups, &BTreeSet::new());
    if joined.is_empty() {
        return joined;
    }
    // The ends that are now in the middle of a side go away too.
    let mut around: BTreeMap<VertexKey, usize> = BTreeMap::new();
    for end in mesh.edges().keys().flat_map(|edge| edge.ends()) {
        *around.entry(end).or_default() += 1;
    }
    let ends: BTreeSet<_> = edges.iter().flat_map(|edge| edge.ends()).collect();
    for end in ends.iter().filter(|end| around.get(end) == Some(&PASSING)) {
        let faces = mesh.faces.values().filter(|face| face.corner_at(*end).is_some());
        if faces.into_iter().all(|face| face.corners.len() > LEAST_CORNERS) {
            for face in mesh.faces.values_mut() {
                face.corners.retain(|corner| corner.vertex != *end);
            }
        }
    }
    mesh.drop_unused(ends);
    joined
}

/// Makes a single face of each group, without the corners at some vertices.
///
/// A group with a hole, or whose border meets itself, stays as it is.
fn join(mesh: &mut EditMesh, groups: Vec<BTreeSet<FaceKey>>, without: &BTreeSet<VertexKey>) -> Vec<FaceKey> {
    let mut joined = Vec::new();
    for group in groups {
        let Some(mut face) = outline(mesh, &group) else {
            continue;
        };
        face.corners.retain(|corner| !without.contains(&corner.vertex));
        let is_change = group.len() > 1 || !without.is_empty();
        if !is_change || face.corners.len() < LEAST_CORNERS {
            continue;
        }
        mesh.faces.retain(|key, _| !group.contains(&key));
        joined.extend(mesh.add_face(face));
    }
    joined
}

/// The face that goes around a group of faces.
fn outline(mesh: &EditMesh, group: &BTreeSet<FaceKey>) -> Option<EditFace> {
    let rim = rim_sides(mesh, group);
    let after: BTreeMap<_, _> = rim.iter().map(|side| (side.ends[0], side)).collect();
    if after.len() != rim.len() {
        return None;
    }
    let start = rim.first()?;
    let mut corners = Vec::new();
    let mut side = start;
    loop {
        corners.push(mesh.faces.get(side.face)?.corners.get(side.corner)?.clone());
        side = after.get(&side.ends[1])?;
        if side == start || corners.len() > rim.len() {
            break;
        }
    }
    (corners.len() == rim.len()).then_some(EditFace {
        surface: mesh.faces.get(start.face)?.surface,
        corners,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::grid;

    #[test]
    fn a_vertex_goes_away_without_a_hole() {
        let (mut mesh, vertices) = grid(2, 2);
        let mut selection = MeshSelection::of_vertices(&mesh, SelectionMode::Vertices, [vertices[4]]);
        Dissolve.apply(&mut mesh, &mut selection).expect("a face");
        assert_eq!((mesh.faces.len(), mesh.vertices.len()), (1, 8));
        let face = mesh.faces.keys().next().expect("a face");
        assert_eq!(mesh.polygon(face).area(), 4.0);
    }

    #[test]
    fn an_edge_goes_away_with_its_ends_that_are_no_use() {
        let (mut mesh, vertices) = grid(2, 1);
        let edge = EdgeKey::new(vertices[1], vertices[4]);
        let mut selection = MeshSelection::of_edges(&mesh, SelectionMode::Edges, [edge]);
        Dissolve.apply(&mut mesh, &mut selection).expect("a face");
        assert_eq!((mesh.faces.len(), mesh.vertices.len()), (1, 4));
        assert!(mesh.is_sound());
    }

    #[test]
    fn faces_become_a_single_one_unless_they_go_around_a_hole() {
        let (mut mesh, _) = grid(3, 3);
        let mut selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        let middle = mesh.faces.keys().nth(4).expect("the middle");
        selection.change(&mesh, [crate::mesh::selection::MeshElement::Face(middle)], false);
        assert!(Dissolve.apply(&mut mesh, &mut selection.clone()).is_err());
        assert_eq!(mesh.faces.len(), 9);
        let mut selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        Dissolve.apply(&mut mesh, &mut selection).expect("a face");
        assert_eq!(
            (mesh.faces.len(), selection.faces.len(), mesh.vertices.len()),
            (1, 1, 12)
        );
    }
}
