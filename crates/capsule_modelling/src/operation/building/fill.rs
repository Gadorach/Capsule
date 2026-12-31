use std::collections::BTreeSet;

use glam::{Quat, Vec3};

use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, VertexKey};
use crate::mesh::selection::{MeshSelection, SelectionMode};
use crate::mesh::topology::EdgeChain;
use crate::operation::OperationRefusal;
use crate::operation::support::NewFace;

/// Most faces an edge has when another one can be added to it.
const OPEN: usize = 1;

/// Adds a face between the selected vertices, or an edge when there are two of them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Fill {
    /// The way the face looks when it touches no other one.
    pub front: Vec3,
    /// Its surface when it touches no other one.
    pub surface: usize,
}

impl Fill {
    /// Adds a face for each closed line of edges, or one for all the vertices.
    ///
    /// # Errors
    /// Fails when there is nothing new to add.
    pub fn apply(&self, mesh: &mut EditMesh, selection: &mut MeshSelection) -> Result<(), OperationRefusal> {
        let edges = mesh.edges();
        let vertices: Vec<_> = selection.vertices.iter().copied().collect();
        if let [first, second] = vertices[..] {
            let edge = EdgeKey::new(first, second);
            if edges.contains_key(&edge) {
                return Err(OperationRefusal::NoNewFace);
            }
            mesh.loose_edges.insert(edge);
            *selection = MeshSelection::of_vertices(mesh, selection.mode(), [first, second]);
            return Ok(());
        }
        let open = selection.edges.iter().filter(|edge| edges[*edge].len() <= OPEN);
        let chains = EdgeChain::all(&open.copied().collect());
        let is_whole = |chain: &EdgeChain| chain.vertices.len() == vertices.len();
        let rounds = match &chains[..] {
            [_, ..] if chains.iter().all(|chain| chain.is_closed) => {
                chains.iter().map(|chain| chain.vertices.clone()).collect()
            }
            [chain] if is_whole(chain) => vec![chain.vertices.clone()],
            [first, second] if first.vertices.len() + second.vertices.len() == vertices.len() => {
                vec![joined(mesh, first, second)]
            }
            _ => vec![around(mesh, &vertices)],
        };
        let known: BTreeSet<BTreeSet<VertexKey>> = mesh
            .faces
            .values()
            .map(|face| face.vertices().collect())
            .collect();
        let new = NewFace {
            edges: &edges,
            front: self.front,
            surface: self.surface,
        };
        let faces = rounds
            .iter()
            .filter(|round| !known.contains(&round.iter().copied().collect()));
        let faces: Vec<_> = faces.map(|round| new.build(mesh, round)).collect();
        let faces: Vec<_> = faces.into_iter().filter_map(|face| mesh.add_face(face)).collect();
        if faces.is_empty() {
            return Err(OperationRefusal::NoNewFace);
        }
        *selection = match selection.mode() {
            SelectionMode::Faces => MeshSelection::of_faces(mesh, SelectionMode::Faces, faces),
            mode => MeshSelection::of_vertices(mesh, mode, vertices),
        };
        Ok(())
    }
}

/// Two lines one after the other, the second one the way that crosses the least.
fn joined(mesh: &EditMesh, first: &EdgeChain, second: &EdgeChain) -> Vec<VertexKey> {
    let place = |vertex: Option<&VertexKey>| vertex.map_or(Vec3::ZERO, |vertex| mesh.place(*vertex));
    let end = place(first.vertices.last());
    let nearest = |vertex| place(vertex).distance_squared(end);
    let mut other = second.vertices.clone();
    if nearest(other.last()) < nearest(other.first()) {
        other.reverse();
    }
    first.vertices.iter().copied().chain(other).collect()
}

/// Vertices in the order they are around their middle.
fn around(mesh: &EditMesh, vertices: &[VertexKey]) -> Vec<VertexKey> {
    let places: Vec<_> = vertices.iter().map(|vertex| mesh.place(*vertex)).collect();
    let centre = places.iter().sum::<Vec3>() / places.len().max(1) as f32;
    let steps: Vec<_> = places.iter().map(|place| *place - centre).collect();
    let pairs = steps.iter().zip(steps.iter().skip(1));
    let normal = pairs.map(|(first, second)| first.cross(*second));
    let normal = normal.max_by(|first, second| first.length_squared().total_cmp(&second.length_squared()));
    let normal = normal.and_then(Vec3::try_normalize).unwrap_or(Vec3::Z);
    let turn = Quat::from_rotation_arc(normal, Vec3::Z);
    let angle = |vertex: &VertexKey| (turn * (mesh.place(*vertex) - centre)).truncate().to_angle();
    let mut sorted = vertices.to_vec();
    sorted.sort_by(|first, second| angle(first).total_cmp(&angle(second)));
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::{cube, grid};

    const FILL: Fill = Fill {
        front: Vec3::Z,
        surface: 0,
    };

    #[test]
    fn a_hole_is_filled_and_looks_outside() {
        let mut mesh = cube();
        let top = mesh
            .faces
            .keys()
            .find(|face| mesh.polygon(*face).normal() == Vec3::Y);
        let lost = mesh.faces.remove(top.expect("the top")).expect("the top");
        let mut selection = MeshSelection::of_edges(&mesh, SelectionMode::Edges, lost.edges());
        FILL.apply(&mut mesh, &mut selection).expect("a face");
        assert_eq!(mesh.faces.len(), 6);
        assert!(
            mesh.faces
                .keys()
                .any(|face| mesh.polygon(face).normal() == Vec3::Y)
        );
        assert!(mesh.edges().values().all(|faces| faces.len() == 2));
        assert_eq!(
            FILL.apply(&mut mesh, &mut selection),
            Err(OperationRefusal::NoNewFace)
        );
    }

    #[test]
    fn vertices_alone_make_a_face_whatever_their_order_is() {
        let (mut mesh, vertices) = grid(1, 1);
        mesh.faces.clear();
        let mut selection = MeshSelection::of_vertices(&mesh, SelectionMode::Vertices, vertices);
        FILL.apply(&mut mesh, &mut selection).expect("a face");
        let face = mesh.faces.keys().next().expect("a face");
        assert!(mesh.polygon(face).area_vector().abs_diff_eq(Vec3::Z, 1e-6));
        assert_eq!(selection.faces.len(), 1);
    }

    #[test]
    fn two_vertices_make_an_edge() {
        let (mut mesh, vertices) = grid(2, 1);
        let ends = [vertices[0], vertices[5]];
        let mut selection = MeshSelection::of_vertices(&mesh, SelectionMode::Vertices, ends);
        FILL.apply(&mut mesh, &mut selection).expect("an edge");
        assert_eq!(selection.edges.len(), 1);
        assert_eq!(
            FILL.apply(&mut mesh, &mut selection),
            Err(OperationRefusal::NoNewFace)
        );
    }

    #[test]
    fn two_edges_that_face_each_other_make_a_face() {
        let (mut mesh, vertices) = grid(3, 1);
        let faces: Vec<_> = mesh.faces.keys().collect();
        mesh.faces.remove(faces[1]);
        let edges = [[1, 5], [6, 2]].map(|[first, second]| EdgeKey::new(vertices[first], vertices[second]));
        let mut selection = MeshSelection::of_edges(&mesh, SelectionMode::Edges, edges);
        FILL.apply(&mut mesh, &mut selection).expect("a face");
        let whole: Vec3 = mesh
            .faces
            .keys()
            .map(|face| mesh.polygon(face).area_vector())
            .sum();
        assert!(whole.abs_diff_eq(Vec3::Z * 3.0, 1e-6));
    }
}
