use std::collections::{BTreeMap, BTreeSet};

use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, FaceKey, VertexKey};

/// Edges around a vertex where a loop goes straight on.
const CROSSING: usize = 4;

/// The edges that go straight on from an edge, on both sides of it, or along the border when it is on one.
#[must_use]
pub fn edge_loop(mesh: &EditMesh, start: EdgeKey) -> BTreeSet<EdgeKey> {
    let faces = mesh.edges();
    let mut around: BTreeMap<VertexKey, Vec<EdgeKey>> = BTreeMap::new();
    for edge in faces.keys() {
        for end in edge.ends() {
            around.entry(end).or_default().push(*edge);
        }
    }
    let mut found = BTreeSet::from([start]);
    for end in start.ends() {
        let (mut edge, mut vertex) = (start, end);
        while let Some(next) = next(&faces, &around[&vertex], edge) {
            if !found.insert(next) {
                break;
            }
            (edge, vertex) = (next, next.other(vertex));
        }
    }
    found
}

/// The edge that goes on after another one, among those around the vertex they share.
fn next(faces: &BTreeMap<EdgeKey, Vec<FaceKey>>, around: &[EdgeKey], edge: EdgeKey) -> Option<EdgeKey> {
    let own = faces.get(&edge)?;
    let mut others = around.iter().copied().filter(|other| *other != edge);
    let only = |mut edges: Vec<EdgeKey>| (edges.len() == 1).then(|| edges.remove(0));
    match own.len() {
        0 => only(others.collect()),
        1 => only(others.filter(|other| faces[other].len() == 1).collect()),
        _ if around.len() == CROSSING => {
            others.find(|other| faces[other].iter().all(|face| !own.contains(face)))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::{cube, grid};

    #[test]
    fn a_loop_goes_straight_on() {
        let (mesh, vertices) = grid(3, 3);
        let edge = |first: usize, second: usize| EdgeKey::new(vertices[first], vertices[second]);
        let found = edge_loop(&mesh, edge(5, 9));
        assert_eq!(found, [edge(1, 5), edge(5, 9), edge(9, 13)].into());
    }

    #[test]
    fn a_loop_on_the_border_follows_it() {
        let (mesh, vertices) = grid(2, 2);
        let found = edge_loop(&mesh, EdgeKey::new(vertices[0], vertices[1]));
        assert_eq!(found.len(), 8);
        assert!(found.iter().all(|edge| !edge.has(vertices[4])));
    }

    #[test]
    fn a_loop_stops_where_three_edges_meet() {
        let mesh = cube();
        let edge = *mesh.edges().keys().next().expect("an edge");
        assert_eq!(edge_loop(&mesh, edge).len(), 1);
    }
}
