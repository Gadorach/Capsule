use glam::Vec3;

use super::cut_faces::{EdgeCuts, cut_faces};
use crate::mesh::EditMesh;
use crate::mesh::element::EdgeKey;
use crate::mesh::selection::{MeshSelection, SelectionMode};
use crate::mesh::topology::EdgeRing;
use crate::operation::OperationRefusal;

/// Cuts every face of a ring, from edge to edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopCut {
    /// An edge of the ring.
    pub edge: EdgeKey,
    /// How many times the ring is cut.
    pub cuts: u32,
    /// How far the cuts are towards an end of the edges, from -1 to 1.
    pub slide: f32,
}

impl LoopCut {
    /// The places where the ring is cut, as shares of the length of its edges.
    fn shares(&self) -> impl Iterator<Item = f32> {
        let parts = (self.cuts + 1) as f32;
        let slide = self.slide.clamp(-1.0, 1.0);
        (1..=self.cuts).map(move |cut| (cut as f32 + slide) / parts)
    }

    /// Cuts the ring, and selects the edges of the cut.
    ///
    /// # Errors
    /// Fails when the edge is not between faces with four sides.
    pub fn apply(&self, mesh: &mut EditMesh, selection: &mut MeshSelection) -> Result<(), OperationRefusal> {
        let ring = EdgeRing::new(mesh, self.edge);
        if ring.faces.is_empty() {
            return Err(OperationRefusal::NoRing);
        }
        let shares: Vec<_> = self.shares().collect();
        let mut cuts = EdgeCuts::new();
        for [first, second] in &ring.edges {
            let edge = EdgeKey::new(*first, *second);
            // The shares of an edge are counted from its first vertex, whichever side of the ring it is on.
            let own = if edge.ends()[0] == *first {
                shares.clone()
            } else {
                shares.iter().rev().map(|share| 1.0 - share).collect()
            };
            cuts.insert(edge, own);
        }
        let mode = match selection.mode() {
            SelectionMode::Faces => SelectionMode::Edges,
            mode => mode,
        };
        let added = cut_faces(mesh, &cuts);
        *selection = MeshSelection::of_vertices(mesh, mode, added);
        Ok(())
    }

    /// The lines the cut would draw.
    #[must_use]
    pub fn preview(&self, mesh: &EditMesh) -> Vec<[Vec3; 2]> {
        let ring = EdgeRing::new(mesh, self.edge);
        let is_closed = ring.faces.len() == ring.edges.len();
        let ends = ring.edges.iter().chain(ring.edges.first().filter(|_| is_closed));
        let ends: Vec<_> = ends.map(|ends| ends.map(|end| mesh.place(end))).collect();
        self.shares()
            .flat_map(|share| {
                let steps = ends.windows(2);
                steps.map(move |step| [step[0], step[1]].map(|[first, second]| first.lerp(second, share)))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::{cube, grid};

    #[test]
    fn a_ring_is_cut_from_border_to_border() {
        let (mut mesh, vertices) = grid(3, 1);
        let cut = LoopCut {
            edge: EdgeKey::new(vertices[0], vertices[4]),
            cuts: 1,
            slide: 0.5,
        };
        assert_eq!(cut.preview(&mesh).len(), 3);
        let mut selection = MeshSelection::none(SelectionMode::Edges);
        cut.apply(&mut mesh, &mut selection).expect("a cut");
        assert_eq!((mesh.faces.len(), selection.edges.len()), (6, 3));
        let heights: Vec<_> = selection
            .vertices
            .iter()
            .map(|vertex| mesh.place(*vertex).y)
            .collect();
        assert!(
            heights
                .iter()
                .all(|height| (height - heights[0]).abs() < 1e-6 && (height - 0.5).abs() > 0.2)
        );
        assert!(
            mesh.faces
                .keys()
                .all(|face| mesh.polygon(face).normal().abs_diff_eq(Vec3::Z, 1e-6))
        );
    }

    #[test]
    fn a_cube_is_cut_all_around() {
        let mut mesh = cube();
        let edge = *mesh.edges().keys().next().expect("an edge");
        let mut selection = MeshSelection::none(SelectionMode::Vertices);
        let cut = LoopCut {
            edge,
            cuts: 2,
            slide: 0.0,
        };
        assert_eq!(cut.preview(&mesh).len(), 8);
        cut.apply(&mut mesh, &mut selection).expect("a cut");
        assert_eq!(
            (mesh.vertices.len(), mesh.faces.len(), selection.edges.len()),
            (16, 14, 12)
        );
        assert!(mesh.edges().values().all(|faces| faces.len() == 2));
    }

    #[test]
    fn a_triangle_has_no_ring() {
        let (mut mesh, vertices) = grid(1, 1);
        let mut selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        super::super::Triangulate
            .apply(&mut mesh, &mut selection)
            .expect("triangles");
        let cut = LoopCut {
            edge: EdgeKey::new(vertices[0], vertices[1]),
            cuts: 1,
            slide: 0.0,
        };
        assert_eq!(
            cut.apply(&mut mesh, &mut selection),
            Err(OperationRefusal::NoRing)
        );
    }
}
