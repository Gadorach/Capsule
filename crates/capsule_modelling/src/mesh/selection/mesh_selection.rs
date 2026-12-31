use std::collections::BTreeSet;

use super::{MeshElement, SelectionMode};
use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, FaceKey, VertexKey};
use crate::mesh::topology::linked_vertices;

/// The vertices, the edges and the faces that are selected.
///
/// Those of the mode are what the player has chosen, and the others are what follows from them: an edge is selected
/// with both of its vertices, a face with all of its corners or of its edges.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MeshSelection {
    /// The vertices.
    pub vertices: BTreeSet<VertexKey>,
    /// The edges.
    pub edges: BTreeSet<EdgeKey>,
    /// The faces.
    pub faces: BTreeSet<FaceKey>,
    /// The last thing that has been selected.
    pub active: Option<MeshElement>,
    mode: SelectionMode,
}

impl MeshSelection {
    /// Nothing, in a mode.
    #[must_use]
    pub fn none(mode: SelectionMode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }

    /// Everything, in a mode.
    #[must_use]
    pub fn all(mesh: &EditMesh, mode: SelectionMode) -> Self {
        let mut selection = Self::none(mode);
        match mode {
            SelectionMode::Vertices => selection.vertices = mesh.vertices.keys().collect(),
            SelectionMode::Edges => selection.edges = mesh.edges().into_keys().collect(),
            SelectionMode::Faces => selection.faces = mesh.faces.keys().collect(),
        }
        selection.settle(mesh);
        selection
    }

    /// Some vertices, and what they select in a mode.
    #[must_use]
    pub fn of_vertices(
        mesh: &EditMesh,
        mode: SelectionMode,
        vertices: impl IntoIterator<Item = VertexKey>,
    ) -> Self {
        let mut selection = Self {
            vertices: vertices.into_iter().collect(),
            ..Self::default()
        };
        selection.settle(mesh);
        selection.set_mode(mesh, mode);
        selection
    }

    /// Some edges, and what they select in a mode.
    #[must_use]
    pub fn of_edges(mesh: &EditMesh, mode: SelectionMode, edges: impl IntoIterator<Item = EdgeKey>) -> Self {
        let mut selection = Self {
            edges: edges.into_iter().collect(),
            ..Self::none(SelectionMode::Edges)
        };
        selection.settle(mesh);
        selection.set_mode(mesh, mode);
        selection
    }

    /// Some faces, and what they select in a mode.
    #[must_use]
    pub fn of_faces(mesh: &EditMesh, mode: SelectionMode, faces: impl IntoIterator<Item = FaceKey>) -> Self {
        let mut selection = Self {
            faces: faces.into_iter().collect(),
            ..Self::none(SelectionMode::Faces)
        };
        selection.settle(mesh);
        selection.set_mode(mesh, mode);
        selection
    }

    /// What the player selects.
    #[must_use]
    pub const fn mode(&self) -> SelectionMode {
        self.mode
    }

    /// Whether nothing is selected.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty()
    }

    /// Selects in another mode, keeping what is whole in it.
    pub fn set_mode(&mut self, mesh: &EditMesh, mode: SelectionMode) {
        self.mode = mode;
        self.settle(mesh);
    }

    /// Whether something is selected.
    #[must_use]
    pub fn has(&self, element: MeshElement) -> bool {
        match element {
            MeshElement::Vertex(vertex) => self.vertices.contains(&vertex),
            MeshElement::Edge(edge) => self.edges.contains(&edge),
            MeshElement::Face(face) => self.faces.contains(&face),
        }
    }

    /// Selects some things of the mode with the others, or takes them away.
    pub fn change(
        &mut self,
        mesh: &EditMesh,
        elements: impl IntoIterator<Item = MeshElement>,
        is_selected: bool,
    ) {
        for element in elements.into_iter().filter(|element| element.mode() == self.mode) {
            match element {
                MeshElement::Vertex(vertex) => put(&mut self.vertices, vertex, is_selected),
                MeshElement::Edge(edge) => put(&mut self.edges, edge, is_selected),
                MeshElement::Face(face) => put(&mut self.faces, face, is_selected),
            }
            self.active = Some(element);
        }
        self.settle(mesh);
    }

    /// Selects what is not selected, and nothing else.
    #[must_use]
    pub fn inverted(&self, mesh: &EditMesh) -> Self {
        let mut others = Self::all(mesh, self.mode);
        match self.mode {
            SelectionMode::Vertices => others.vertices.retain(|vertex| !self.vertices.contains(vertex)),
            SelectionMode::Edges => others.edges.retain(|edge| !self.edges.contains(edge)),
            SelectionMode::Faces => others.faces.retain(|face| !self.faces.contains(face)),
        }
        others.settle(mesh);
        others
    }

    /// Selects everything that is linked to what is selected.
    #[must_use]
    pub fn linked(&self, mesh: &EditMesh) -> Self {
        Self::of_vertices(
            mesh,
            self.mode,
            linked_vertices(mesh, self.vertices.iter().copied()),
        )
    }

    /// Selects what touches what is selected too.
    #[must_use]
    pub fn grown(&self, mesh: &EditMesh) -> Self {
        let mut grown = self.clone();
        let touches = |vertex: &VertexKey| self.vertices.contains(vertex);
        match self.mode {
            SelectionMode::Vertices => {
                for edge in mesh.edges().into_keys() {
                    if edge.ends().iter().any(touches) {
                        grown.vertices.extend(edge.ends());
                    }
                }
            }
            SelectionMode::Edges => {
                let edges = mesh.edges().into_keys();
                grown
                    .edges
                    .extend(edges.filter(|edge| edge.ends().iter().any(touches)));
            }
            SelectionMode::Faces => {
                let faces = mesh.faces.iter();
                let faces = faces.filter(|(_, face)| face.vertices().any(|vertex| touches(&vertex)));
                grown.faces.extend(faces.map(|(face, _)| face));
            }
        }
        grown.settle(mesh);
        grown
    }

    /// Leaves what touches something that is not selected.
    #[must_use]
    pub fn shrunk(&self, mesh: &EditMesh) -> Self {
        let mut shrunk = self.inverted(mesh).grown(mesh).inverted(mesh);
        shrunk.active = self.active;
        shrunk.settle(mesh);
        shrunk
    }

    /// Leaves what only belongs to surfaces that are not seen.
    pub fn leave_unseen(&mut self, mesh: &EditMesh, is_seen: impl Fn(usize) -> bool) {
        let mut unseen = Self::none(SelectionMode::Faces);
        for (key, face) in &mesh.faces {
            if !is_seen(face.surface) {
                unseen.faces.insert(key);
                unseen.edges.extend(face.edges());
                unseen.vertices.extend(face.vertices());
            }
        }
        for (_, face) in mesh.faces.iter().filter(|(_, face)| is_seen(face.surface)) {
            for edge in face.edges() {
                unseen.edges.remove(&edge);
            }
            for vertex in face.vertices() {
                unseen.vertices.remove(&vertex);
            }
        }
        self.faces.retain(|face| !unseen.faces.contains(face));
        self.edges.retain(|edge| !unseen.edges.contains(edge));
        self.vertices.retain(|vertex| !unseen.vertices.contains(vertex));
        self.settle(mesh);
    }

    /// Forgets what does not exist any more, and finds again what follows from what the mode selects.
    pub fn settle(&mut self, mesh: &EditMesh) {
        match self.mode {
            SelectionMode::Vertices => {
                self.vertices.retain(|vertex| mesh.vertices.contains_key(*vertex));
                let has = |vertex: &VertexKey| self.vertices.contains(vertex);
                let edges = mesh.edges().into_keys();
                self.edges = edges.filter(|edge| edge.ends().iter().all(has)).collect();
                let faces = mesh.faces.iter();
                let faces = faces.filter(|(_, face)| face.vertices().all(|vertex| has(&vertex)));
                self.faces = faces.map(|(face, _)| face).collect();
            }
            SelectionMode::Edges => {
                let edges = mesh.edges();
                self.edges.retain(|edge| edges.contains_key(edge));
                self.vertices = self.edges.iter().flat_map(|edge| edge.ends()).collect();
                let faces = mesh.faces.iter();
                let faces = faces.filter(|(_, face)| face.edges().all(|edge| self.edges.contains(&edge)));
                self.faces = faces.map(|(face, _)| face).collect();
            }
            SelectionMode::Faces => {
                self.faces.retain(|face| mesh.faces.contains_key(*face));
                let faces = self.faces.iter().filter_map(|face| mesh.faces.get(*face));
                self.edges = faces.clone().flat_map(|face| face.edges()).collect();
                self.vertices = faces.flat_map(|face| face.vertices()).collect();
            }
        }
        self.active = self.active.filter(|active| self.has(*active));
    }
}

/// Puts something in a set, or takes it away.
fn put<T: Ord>(set: &mut BTreeSet<T>, value: T, is_in: bool) {
    if is_in {
        set.insert(value);
    } else {
        set.remove(&value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::grid;

    #[test]
    fn vertices_select_the_edges_and_the_faces_between_them() {
        let (mesh, vertices) = grid(2, 1);
        let corners = [0, 1, 3, 4].map(|vertex| vertices[vertex]);
        let selection = MeshSelection::of_vertices(&mesh, SelectionMode::Vertices, corners);
        assert_eq!((selection.edges.len(), selection.faces.len()), (4, 1));
        let faces = MeshSelection::of_vertices(&mesh, SelectionMode::Faces, corners);
        assert_eq!(faces.vertices.len(), 4);
        assert_eq!(faces.mode(), SelectionMode::Faces);
        let lost = MeshSelection::of_vertices(&mesh, SelectionMode::Edges, [vertices[0], vertices[4]]);
        assert!(lost.is_empty());
    }

    #[test]
    fn edges_do_not_select_a_face_they_do_not_go_around() {
        let (mesh, _) = grid(1, 1);
        let edges: Vec<_> = mesh.edges().into_keys().collect();
        let selection = MeshSelection::of_edges(&mesh, SelectionMode::Edges, edges[..3].iter().copied());
        assert_eq!((selection.vertices.len(), selection.faces.len()), (4, 0));
        assert_eq!(selection.inverted(&mesh).edges, [edges[3]].into());
    }

    #[test]
    fn a_selection_grows_and_shrinks() {
        let (mesh, vertices) = grid(4, 4);
        let one = MeshSelection::of_vertices(&mesh, SelectionMode::Vertices, [vertices[12]]);
        let grown = one.grown(&mesh);
        assert_eq!(grown.vertices.len(), 5);
        assert_eq!(grown.shrunk(&mesh).vertices, one.vertices);
        let faces = MeshSelection::of_faces(&mesh, SelectionMode::Faces, mesh.faces.keys().take(1));
        assert_eq!(faces.grown(&mesh).faces.len(), 4);
        assert_eq!(faces.linked(&mesh).faces.len(), 16);
    }

    #[test]
    fn the_last_thing_selected_is_the_active_one() {
        let (mesh, vertices) = grid(1, 1);
        let mut selection = MeshSelection::none(SelectionMode::Vertices);
        let element = MeshElement::Vertex(vertices[2]);
        selection.change(&mesh, [element], true);
        assert_eq!(selection.active, Some(element));
        selection.change(
            &mesh,
            [MeshElement::Edge(EdgeKey::new(vertices[0], vertices[1]))],
            true,
        );
        assert_eq!(selection.vertices, [vertices[2]].into());
        selection.change(&mesh, [element], false);
        assert_eq!((selection.is_empty(), selection.active), (true, None));
    }

    #[test]
    fn what_is_not_seen_is_left() {
        let (mut mesh, vertices) = grid(2, 1);
        if let Some(face) = mesh.faces.values_mut().next() {
            face.surface = 1;
        }
        for (mode, counts) in [
            (SelectionMode::Vertices, [4, 4, 1]),
            (SelectionMode::Edges, [4, 4, 1]),
            (SelectionMode::Faces, [4, 4, 1]),
        ] {
            let mut selection = MeshSelection::all(&mesh, mode);
            selection.leave_unseen(&mesh, |surface| surface == 0);
            let found = [
                selection.vertices.len(),
                selection.edges.len(),
                selection.faces.len(),
            ];
            assert_eq!(found, counts, "{mode:?}");
            assert!(!selection.vertices.contains(&vertices[0]));
        }
    }
}
