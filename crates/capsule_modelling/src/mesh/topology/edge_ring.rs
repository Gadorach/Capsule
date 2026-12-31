use std::collections::BTreeMap;

use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, FaceKey, VertexKey};

/// Sides of the faces a ring goes across.
const SIDES: usize = 4;

/// Edges that face one another across faces with four sides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeRing {
    /// The edges in their order, the first vertex of each one being on the same side of the ring.
    pub edges: Vec<[VertexKey; 2]>,
    /// The faces they cross.
    pub faces: Vec<FaceKey>,
}

impl EdgeRing {
    /// Follows a ring from an edge, on both sides of it.
    #[must_use]
    pub fn new(mesh: &EditMesh, start: EdgeKey) -> Self {
        let faces = mesh.edges();
        let mut ring = Self {
            edges: vec![start.ends()],
            faces: Vec::new(),
        };
        // Once ahead of the first edge, then behind it unless the ring has come back to it.
        for _ in 0..2 {
            while let Some((face, across)) = ring.next(mesh, &faces) {
                ring.faces.push(face);
                if across == ring.edges[0] {
                    return ring;
                }
                ring.edges.push(across);
            }
            ring.edges.reverse();
            ring.faces.reverse();
        }
        ring
    }

    /// The face after the last edge, with its side across this edge.
    fn next(
        &self,
        mesh: &EditMesh,
        faces: &BTreeMap<EdgeKey, Vec<FaceKey>>,
    ) -> Option<(FaceKey, [VertexKey; 2])> {
        let [first, second] = *self.edges.last()?;
        let around = faces.get(&EdgeKey::new(first, second))?;
        let mut ahead = around.iter().filter(|face| !self.faces.contains(face));
        ahead.find_map(|key| {
            let face = mesh.faces.get(*key).filter(|face| face.corners.len() == SIDES)?;
            let corner = face.corner_at(first)?;
            let vertex = |steps: usize| face.corners[(corner + steps) % SIDES].vertex;
            let across = if vertex(1) == second {
                [vertex(SIDES - 1), vertex(2)]
            } else {
                [vertex(1), vertex(2)]
            };
            Some((*key, across))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::{cube, grid};

    #[test]
    fn a_ring_goes_from_border_to_border() {
        let (mesh, vertices) = grid(3, 2);
        let ring = EdgeRing::new(&mesh, EdgeKey::new(vertices[1], vertices[5]));
        assert_eq!((ring.edges.len(), ring.faces.len()), (4, 3));
        let heights = ring.edges.iter().map(|[first, _]| mesh.place(*first).y);
        let heights: Vec<_> = heights.collect();
        assert!(heights.iter().all(|height| *height == heights[0]), "{heights:?}");
        let across: Vec<_> = ring.edges.iter().map(|[first, _]| mesh.place(*first).x).collect();
        assert!(
            across.is_sorted() || across.iter().rev().is_sorted(),
            "{across:?}"
        );
    }

    #[test]
    fn a_ring_around_a_cube_comes_back() {
        let mesh = cube();
        let edge = *mesh.edges().keys().next().expect("an edge");
        let ring = EdgeRing::new(&mesh, edge);
        assert_eq!((ring.edges.len(), ring.faces.len()), (4, 4));
    }
}
