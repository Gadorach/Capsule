use std::collections::{BTreeMap, BTreeSet};

use glam::Vec3;

use super::MergeKind;
use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, VertexKey, VertexWeights};
use crate::mesh::selection::{MeshElement, MeshSelection, SelectionMode};
use crate::operation::OperationRefusal;
use crate::operation::support::NormalKeeper;

/// Makes one vertex of several ones, without the faces that lose their area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Merge {
    /// Where they go.
    pub kind: MergeKind,
}

impl Merge {
    /// Merges the selected vertices, and selects what they have become.
    ///
    /// # Errors
    /// Fails when nothing is selected, or when there is no last vertex to go to.
    pub fn apply(self, mesh: &mut EditMesh, selection: &mut MeshSelection) -> Result<(), OperationRefusal> {
        if selection.is_empty() {
            return Err(OperationRefusal::NothingSelected);
        }
        let all: Vec<_> = selection.vertices.iter().copied().collect();
        let (groups, place) = match self.kind {
            MergeKind::Centre => (vec![all], None),
            MergeKind::Last => {
                let Some(MeshElement::Vertex(last)) = selection.active else {
                    return Err(OperationRefusal::NoActiveVertex);
                };
                (vec![all], Some(mesh.place(last)))
            }
            MergeKind::Each => (linked_groups(selection), None),
            MergeKind::Distance(distance) => (close_groups(mesh, &all, distance), None),
        };
        let keeps_first = matches!(self.kind, MergeKind::Distance(_));
        let keeper = NormalKeeper::new(mesh, &selection.vertices);
        let mut into = BTreeMap::new();
        for group in &groups {
            let [first, ..] = group[..] else {
                continue;
            };
            let share = 1.0 / group.len() as f32;
            let middle: Vec3 = group.iter().map(|vertex| mesh.place(*vertex) * share).sum();
            let weights = group.iter().filter_map(|vertex| mesh.vertices.get(*vertex));
            let weights = VertexWeights::blend(weights.map(|vertex| (vertex.weights, share)));
            if let Some(vertex) = mesh.vertices.get_mut(first)
                && !keeps_first
            {
                vertex.position = place.unwrap_or(middle);
                vertex.weights = weights;
            }
            into.extend(group.iter().map(|vertex| (*vertex, first)));
        }
        keeper.follow(mesh, None);
        gather(mesh, &into);
        let left: BTreeSet<_> = into.into_values().collect();
        *selection = MeshSelection::of_vertices(mesh, SelectionMode::Vertices, left);
        Ok(())
    }
}

/// Puts vertices where others are, and takes away what has no area or is there twice.
fn gather(mesh: &mut EditMesh, into: &BTreeMap<VertexKey, VertexKey>) {
    let target = |vertex: VertexKey| into.get(&vertex).copied().unwrap_or(vertex);
    let mut known = BTreeSet::new();
    let faces: Vec<_> = mesh.faces.keys().collect();
    for key in faces {
        let Some(face) = mesh.faces.get_mut(key) else {
            continue;
        };
        if !face.vertices().any(|vertex| into.contains_key(&vertex)) {
            continue;
        }
        let mut seen = BTreeSet::new();
        for corner in &mut face.corners {
            corner.vertex = target(corner.vertex);
        }
        face.corners.retain(|corner| seen.insert(corner.vertex));
        let mut round: Vec<_> = face.vertices().collect();
        let least = (0..round.len()).min_by_key(|corner| round[*corner]);
        round.rotate_left(least.unwrap_or_default());
        if seen.len() < 3 || !known.insert(round) {
            mesh.faces.remove(key);
        }
    }
    let loose = std::mem::take(&mut mesh.loose_edges);
    let drawn = mesh.edges();
    let loose = loose.into_iter().map(|edge| edge.ends().map(target));
    let loose = loose.filter(|[first, second]| first != second);
    let loose = loose.map(|[first, second]| EdgeKey::new(first, second));
    mesh.loose_edges = loose.filter(|edge| !drawn.contains_key(edge)).collect();
    let gone = into.iter().filter(|(vertex, target)| vertex != target);
    for (vertex, _) in gone {
        mesh.vertices.remove(*vertex);
    }
}

/// The selected vertices, gathered with those that selected edges link to them.
fn linked_groups(selection: &MeshSelection) -> Vec<Vec<VertexKey>> {
    let mut left = selection.vertices.clone();
    let mut around: BTreeMap<VertexKey, Vec<VertexKey>> = BTreeMap::new();
    for edge in &selection.edges {
        for end in edge.ends() {
            around.entry(end).or_default().push(edge.other(end));
        }
    }
    let mut groups = Vec::new();
    while let Some(first) = left.pop_first() {
        let mut group = vec![first];
        let mut reached = 0;
        while let Some(vertex) = group.get(reached).copied() {
            reached += 1;
            let others = around.get(&vertex).into_iter().flatten();
            group.extend(others.filter(|other| left.remove(other)));
        }
        groups.push(group);
    }
    groups
}

/// Vertices gathered with those that are close to the first one of each group.
fn close_groups(mesh: &EditMesh, vertices: &[VertexKey], distance: f32) -> Vec<Vec<VertexKey>> {
    // Along an axis, only the vertices that come soon after another one can be close to it.
    let mut sorted: Vec<_> = vertices
        .iter()
        .map(|vertex| (mesh.place(*vertex), *vertex))
        .collect();
    sorted.sort_by(|(first, _), (second, _)| first.x.total_cmp(&second.x));
    let mut taken = BTreeSet::new();
    let mut groups = Vec::new();
    for (position, (place, vertex)) in sorted.iter().enumerate() {
        if taken.contains(vertex) {
            continue;
        }
        let ahead = sorted[position..].iter();
        let ahead = ahead.take_while(|(other, _)| other.x - place.x <= distance);
        let close =
            ahead.filter(|(other, vertex)| other.distance(*place) <= distance && !taken.contains(vertex));
        let close: Vec<_> = close.map(|(_, vertex)| *vertex).collect();
        taken.extend(close.iter().copied());
        if close.len() > 1 {
            groups.push(close);
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::{cube, grid};

    #[test]
    fn vertices_become_one_at_their_middle() {
        let (mut mesh, vertices) = grid(3, 1);
        let middle = [vertices[1], vertices[2]];
        let mut selection = MeshSelection::of_vertices(&mesh, SelectionMode::Vertices, middle);
        Merge {
            kind: MergeKind::Centre,
        }
        .apply(&mut mesh, &mut selection)
        .expect("a vertex");
        assert_eq!((mesh.vertices.len(), mesh.faces.len()), (7, 3));
        let left = selection.vertices.first().copied().expect("a vertex");
        assert_eq!(mesh.place(left), Vec3::X * 1.5);
        assert!(mesh.is_sound());
    }

    #[test]
    fn vertices_go_to_the_last_one() {
        let (mut mesh, vertices) = grid(1, 1);
        let mut selection = MeshSelection::none(SelectionMode::Vertices);
        let last = |selection: &mut MeshSelection, vertex: usize| {
            selection.change(&mesh, [MeshElement::Vertex(vertices[vertex])], true);
        };
        last(&mut selection, 0);
        last(&mut selection, 3);
        let kind = MergeKind::Last;
        Merge { kind }.apply(&mut mesh, &mut selection).expect("a vertex");
        assert_eq!((mesh.vertices.len(), mesh.faces.len()), (3, 1));
        let left = selection.vertices.first().copied().expect("a vertex");
        assert_eq!(mesh.place(left), Vec3::new(1.0, 1.0, 0.0));
        selection.active = None;
        let refused = Merge { kind }.apply(&mut mesh, &mut selection);
        assert_eq!(refused, Err(OperationRefusal::NoActiveVertex));
    }

    #[test]
    fn close_vertices_become_one_and_close_the_shape() {
        let mut mesh = cube();
        let faces: Vec<_> = mesh.faces.keys().collect();
        for face in faces {
            crate::operation::support::split_off(&mut mesh, &[face].into());
        }
        assert_eq!(mesh.vertices.len(), 24);
        let mut selection = MeshSelection::all(&mesh, SelectionMode::Vertices);
        let kind = MergeKind::Distance(0.01);
        Merge { kind }.apply(&mut mesh, &mut selection).expect("a cube");
        assert_eq!((mesh.vertices.len(), mesh.faces.len()), (8, 6));
        assert!(mesh.edges().values().all(|faces| faces.len() == 2));
    }

    #[test]
    fn each_group_becomes_a_vertex_of_its_own() {
        let (mut mesh, vertices) = grid(3, 1);
        let ends = [0, 4, 3, 7].map(|vertex| vertices[vertex]);
        let mut selection = MeshSelection::of_vertices(&mesh, SelectionMode::Vertices, ends);
        Merge {
            kind: MergeKind::Each,
        }
        .apply(&mut mesh, &mut selection)
        .expect("two vertices");
        assert_eq!(
            (selection.vertices.len(), mesh.vertices.len(), mesh.faces.len()),
            (2, 6, 3)
        );
    }
}
