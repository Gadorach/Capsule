use std::collections::{BTreeMap, BTreeSet};

use crate::mesh::EditMesh;
use crate::mesh::element::EdgeKey;
use crate::mesh::selection::MeshSelection;
use crate::operation::OperationRefusal;

/// Adds a copy of what is selected at the same place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Duplicate;

impl Duplicate {
    /// Adds the copy, and selects it.
    ///
    /// # Errors
    /// Fails when nothing is selected.
    pub fn apply(self, mesh: &mut EditMesh, selection: &mut MeshSelection) -> Result<(), OperationRefusal> {
        if selection.is_empty() {
            return Err(OperationRefusal::NothingSelected);
        }
        let mode = selection.mode();
        let copies: BTreeMap<_, _> = selection
            .vertices
            .iter()
            .map(|vertex| (*vertex, mesh.copy_vertex(*vertex)))
            .collect();
        let mut drawn = BTreeSet::new();
        let mut faces = Vec::new();
        for key in &selection.faces {
            let Some(mut face) = mesh.faces.get(*key).cloned() else {
                continue;
            };
            drawn.extend(face.edges());
            for corner in &mut face.corners {
                corner.vertex = copies[&corner.vertex];
            }
            faces.extend(mesh.add_face(face));
        }
        let copy = |edge: &EdgeKey| {
            let [first, second] = edge.ends().map(|end| copies[&end]);
            EdgeKey::new(first, second)
        };
        let loose = selection.edges.iter().filter(|edge| !drawn.contains(edge));
        mesh.loose_edges.extend(loose.map(copy));
        *selection = if selection.faces.is_empty() {
            MeshSelection::of_vertices(mesh, mode, copies.into_values())
        } else {
            MeshSelection::of_faces(mesh, mode, faces)
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::{cube, grid};

    #[test]
    fn a_copy_shares_nothing_with_what_it_comes_from() {
        let mut mesh = cube();
        let mut selection = MeshSelection::all(&mesh, SelectionMode::Vertices);
        Duplicate.apply(&mut mesh, &mut selection).expect("a copy");
        assert_eq!((mesh.vertices.len(), mesh.faces.len()), (16, 12));
        assert_eq!(selection.faces.len(), 6);
        assert_eq!(selection.linked(&mesh).vertices.len(), 8);
        assert!(mesh.is_sound());
    }

    #[test]
    fn an_edge_alone_is_copied_as_an_edge() {
        let (mut mesh, _) = grid(1, 1);
        let edge = mesh.edges().into_keys().next();
        let mut selection = MeshSelection::of_edges(&mesh, SelectionMode::Edges, edge);
        Duplicate.apply(&mut mesh, &mut selection).expect("a copy");
        assert_eq!((mesh.loose_edges.len(), selection.edges.len()), (1, 1));
    }
}
