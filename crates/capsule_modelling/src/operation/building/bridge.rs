use std::collections::BTreeSet;

use glam::Vec3;

use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, VertexKey};
use crate::mesh::selection::MeshSelection;
use crate::mesh::topology::EdgeChain;
use crate::operation::OperationRefusal;
use crate::operation::support::{NewFace, rim_sides};

/// Adds faces between two lines of edges, which are both closed or both open.
///
/// Selected faces are taken away first, so that a bridge goes from hole to hole.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bridge {
    /// The way the faces look when they touch no other one.
    pub front: Vec3,
    /// Their surface when they touch no other one.
    pub surface: usize,
}

impl Bridge {
    /// Adds the faces, and selects them.
    ///
    /// # Errors
    /// Fails when the selection is not two lines.
    pub fn apply(&self, mesh: &mut EditMesh, selection: &mut MeshSelection) -> Result<(), OperationRefusal> {
        let mut edges = selection.edges.clone();
        if !selection.faces.is_empty() {
            let faces = selection.faces.iter().filter_map(|face| mesh.faces.get(*face));
            let inside: BTreeSet<_> = faces.flat_map(|face| face.edges()).collect();
            let rim = rim_sides(mesh, &selection.faces).into_iter();
            let rim: BTreeSet<_> = rim.map(|side| EdgeKey::new(side.ends[0], side.ends[1])).collect();
            edges.retain(|edge| !inside.contains(edge) || rim.contains(edge));
        }
        let chains = EdgeChain::all(&edges);
        let [first, second] = &chains[..] else {
            return Err(OperationRefusal::NotTwoLines);
        };
        if first.is_closed != second.is_closed {
            return Err(OperationRefusal::NotTwoLines);
        }
        mesh.faces.retain(|face, _| !selection.faces.contains(&face));
        let second = facing(mesh, first, second);
        let around = mesh.edges();
        let new = NewFace {
            edges: &around,
            front: self.front,
            surface: self.surface,
        };
        let steps = steps(&first.vertices, &second, first.is_closed);
        let mut faces: Vec<_> = steps.iter().map(|corners| new.build(mesh, corners)).collect();
        // Every face goes the way of the first one that touches another one.
        let touches = |corners: &Vec<VertexKey>| {
            let sides = corners.windows(2).map(|side| EdgeKey::new(side[0], side[1]));
            sides.into_iter().any(|edge| around.contains_key(&edge))
        };
        let guide = steps.iter().position(touches).unwrap_or_default();
        let goes = |face: usize| {
            let start = steps[face][0];
            faces[face].goes(start, steps[face][1])
        };
        let way = goes(guide);
        let turned: Vec<_> = (0..faces.len()).filter(|face| goes(*face) != way).collect();
        for face in turned {
            faces[face].flip();
        }
        let faces: Vec<_> = faces.into_iter().filter_map(|face| mesh.add_face(face)).collect();
        *selection = MeshSelection::of_faces(mesh, selection.mode(), faces);
        Ok(())
    }
}

/// The vertices of the second line, in the order that goes along the first one as closely as it can.
fn facing(mesh: &EditMesh, first: &EdgeChain, second: &EdgeChain) -> Vec<VertexKey> {
    let count = second.vertices.len();
    let share = |position: usize| position * count / first.vertices.len().max(1);
    let length = |other: &[VertexKey]| -> f32 {
        let pairs = first.vertices.iter().enumerate();
        pairs
            .map(|(position, vertex)| mesh.place(*vertex).distance(mesh.place(other[share(position)])))
            .sum()
    };
    let mut reversed = second.vertices.clone();
    reversed.reverse();
    let turns = if second.is_closed { count } else { 1 };
    let orders = [second.vertices.clone(), reversed].into_iter().flat_map(|order| {
        (0..turns).map(move |turn| {
            let mut order = order.clone();
            order.rotate_left(turn);
            order
        })
    });
    orders
        .min_by(|one, other| length(one).total_cmp(&length(other)))
        .unwrap_or_default()
}

/// The corners of the faces between two lines, which go along the first one first.
fn steps(first: &[VertexKey], second: &[VertexKey], is_closed: bool) -> Vec<Vec<VertexKey>> {
    let sides = |line: &[VertexKey]| if is_closed { line.len() } else { line.len() - 1 };
    let (along, across) = (sides(first), sides(second));
    let at = |line: &[VertexKey], position: usize| line[position % line.len()];
    let (mut one, mut other) = (0, 0);
    let mut faces = Vec::new();
    while one < along || other < across {
        // The line that is behind, as a share of its length, goes on first.
        let (next_one, next_other) = ((one + 1) * across, (other + 1) * along);
        let goes_one = one < along && (other == across || next_one <= next_other);
        let goes_other = other < across && (one == along || next_other <= next_one);
        let start = [at(first, one), at(second, other)];
        let mut face = vec![start[0]];
        if goes_one {
            one += 1;
            face.push(at(first, one));
        }
        if goes_other {
            other += 1;
            face.push(at(second, other));
        }
        face.push(start[1]);
        faces.push(face);
    }
    faces
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::{cube, grid};

    #[test]
    fn a_bridge_goes_from_a_box_to_another_one() {
        let mut mesh = cube();
        let top = mesh
            .faces
            .keys()
            .find(|face| mesh.polygon(*face).normal() == Vec3::X);
        let mut selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        super::super::Duplicate
            .apply(&mut mesh, &mut selection)
            .expect("a copy");
        for vertex in &selection.vertices {
            mesh.vertices[*vertex].position.x += 6.0;
        }
        let other = selection.faces.iter().copied();
        let other = other
            .into_iter()
            .find(|face| mesh.polygon(*face).normal() == Vec3::NEG_X);
        let mut selection =
            MeshSelection::of_faces(&mesh, SelectionMode::Faces, top.into_iter().chain(other));
        Bridge::default()
            .apply(&mut mesh, &mut selection)
            .expect("a bridge");
        assert_eq!((mesh.faces.len(), selection.faces.len()), (14, 4));
        assert!(mesh.edges().values().all(|faces| faces.len() == 2));
        let faces = mesh.faces.keys().map(|face| mesh.polygon(face));
        let volume: f32 = faces
            .map(|face| face.centre().dot(face.area_vector()) / 3.0)
            .sum();
        assert!((volume - 32.0).abs() < 1e-3, "{volume}");
    }

    #[test]
    fn a_line_with_fewer_vertices_has_triangles() {
        let (mesh, vertices) = grid(4, 1);
        let faces = steps(&vertices[..5], &vertices[5..8], false);
        let whole: usize = faces.iter().map(|face| face.len() - 2).sum();
        assert_eq!(whole, 6);
        assert!(faces.iter().all(|face| (3..=4).contains(&face.len())));
        let mut mesh = mesh;
        let edge = mesh.edges().into_keys().next();
        let mut one = MeshSelection::of_edges(&mesh, SelectionMode::Edges, edge);
        let refused = Bridge::default().apply(&mut mesh, &mut one);
        assert_eq!(refused, Err(OperationRefusal::NotTwoLines));
    }
}
