use std::collections::{BTreeMap, BTreeSet};

use capsule_model::polygon::Polygon;
use glam::Vec3;
use slotmap::SlotMap;

use super::element::{EdgeKey, EditFace, EditVertex, FaceKey, VertexKey};

/// Fewest corners a face can have.
const LEAST_CORNERS: usize = 3;

/// The geometry of a part, as faces that share their vertices.
///
/// Any number of faces can share an edge, and a vertex or an edge can have no face at all: it is then something the
/// player builds with, which nothing draws in the game.
#[derive(Debug, Clone, Default)]
pub struct EditMesh {
    /// Its vertices.
    pub vertices: SlotMap<VertexKey, EditVertex>,
    /// Its faces.
    pub faces: SlotMap<FaceKey, EditFace>,
    /// Its edges that have no face.
    pub loose_edges: BTreeSet<EdgeKey>,
}

impl EditMesh {
    /// Where a vertex is.
    #[must_use]
    pub fn place(&self, vertex: VertexKey) -> Vec3 {
        self.vertices
            .get(vertex)
            .map_or(Vec3::ZERO, |vertex| vertex.position)
    }

    /// Where the corners of a face are.
    #[must_use]
    pub fn polygon(&self, face: FaceKey) -> Polygon {
        let face = self.faces.get(face);
        let vertices = face.into_iter().flat_map(EditFace::vertices);
        Polygon {
            places: vertices.map(|vertex| self.place(vertex)).collect(),
        }
    }

    /// Adds a face, unless it has fewer than three different vertices.
    pub fn add_face(&mut self, mut face: EditFace) -> Option<FaceKey> {
        let mut seen = BTreeSet::new();
        face.corners.retain(|corner| seen.insert(corner.vertex));
        (face.corners.len() >= LEAST_CORNERS).then(|| {
            for edge in face.edges() {
                self.loose_edges.remove(&edge);
            }
            self.faces.insert(face)
        })
    }

    /// Adds a copy of a vertex at the same place.
    pub fn copy_vertex(&mut self, vertex: VertexKey) -> VertexKey {
        let copy = self.vertices.get(vertex).copied().unwrap_or_default();
        self.vertices.insert(copy)
    }

    /// The edges of the faces, with the faces around each one, and those that have none.
    #[must_use]
    pub fn edges(&self) -> BTreeMap<EdgeKey, Vec<FaceKey>> {
        let mut edges: BTreeMap<_, Vec<_>> =
            self.loose_edges.iter().map(|edge| (*edge, Vec::new())).collect();
        for (key, face) in &self.faces {
            for edge in face.edges() {
                edges.entry(edge).or_default().push(key);
            }
        }
        edges
    }

    /// Takes away the faces and the loose edges that have lost a vertex.
    pub fn drop_broken(&mut self) {
        let vertices = &self.vertices;
        self.faces
            .retain(|_, face| face.vertices().all(|vertex| vertices.contains_key(vertex)));
        self.loose_edges
            .retain(|edge| edge.ends().iter().all(|vertex| vertices.contains_key(*vertex)));
    }

    /// Takes away some vertices when no face and no edge uses them any more.
    pub fn drop_unused(&mut self, vertices: impl IntoIterator<Item = VertexKey>) {
        let mut unused: BTreeSet<_> = vertices.into_iter().collect();
        for vertex in self.faces.values().flat_map(EditFace::vertices) {
            unused.remove(&vertex);
        }
        for vertex in self.loose_edges.iter().flat_map(|edge| edge.ends()) {
            unused.remove(&vertex);
        }
        self.vertices.retain(|vertex, _| !unused.contains(&vertex));
    }

    /// Whether everything names vertices that exist, and every face has enough different ones.
    #[must_use]
    pub fn is_sound(&self) -> bool {
        let is_whole = |face: &EditFace| {
            let vertices: BTreeSet<_> = face.vertices().collect();
            vertices.len() == face.corners.len()
                && vertices.len() >= LEAST_CORNERS
                && vertices.iter().all(|vertex| self.vertices.contains_key(*vertex))
        };
        let ends = self.loose_edges.iter().flat_map(|edge| edge.ends());
        self.faces.values().all(is_whole) && ends.into_iter().all(|vertex| self.vertices.contains_key(vertex))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::grid;

    #[test]
    fn the_edges_know_the_faces_around_them() {
        let (mesh, vertices) = grid(2, 1);
        let edges = mesh.edges();
        assert_eq!(edges.len(), 7);
        let middle = EdgeKey::new(vertices[1], vertices[4]);
        assert_eq!(edges[&middle].len(), 2);
        assert!(mesh.is_sound());
    }

    #[test]
    fn what_loses_a_vertex_goes_away() {
        let (mut mesh, vertices) = grid(2, 1);
        mesh.vertices.remove(vertices[0]);
        mesh.drop_broken();
        assert_eq!(mesh.faces.len(), 1);
        mesh.drop_unused(vertices);
        assert_eq!(mesh.vertices.len(), 4);
        assert!(mesh.is_sound());
    }

    #[test]
    fn a_face_needs_three_vertices() {
        let (mut mesh, _) = grid(1, 1);
        let mut face = mesh.faces.values().next().cloned().expect("a face");
        face.corners[1] = face.corners[0].clone();
        face.corners[2] = face.corners[0].clone();
        assert_eq!(mesh.add_face(face), None);
    }
}
