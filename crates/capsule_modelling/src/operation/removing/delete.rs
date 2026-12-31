use std::collections::BTreeSet;

use super::DeleteKind;
use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, EditFace, FaceKey};
use crate::mesh::selection::MeshSelection;
use crate::operation::OperationRefusal;

/// Takes away what is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delete {
    /// What goes away with it.
    pub kind: DeleteKind,
}

impl Delete {
    /// Takes it away, and leaves nothing selected.
    ///
    /// # Errors
    /// Fails when nothing of the kind is selected.
    pub fn apply(self, mesh: &mut EditMesh, selection: &mut MeshSelection) -> Result<(), OperationRefusal> {
        match self.kind {
            DeleteKind::Vertices => {
                if selection.vertices.is_empty() {
                    return Err(OperationRefusal::NothingSelected);
                }
                let vertices = &selection.vertices;
                let left = remove_faces(mesh, |_, face| {
                    face.vertices().any(|vertex| vertices.contains(&vertex))
                });
                mesh.loose_edges.extend(left);
                mesh.vertices.retain(|vertex, _| !vertices.contains(&vertex));
                mesh.drop_broken();
            }
            DeleteKind::Edges => {
                if selection.edges.is_empty() {
                    return Err(OperationRefusal::NoEdge);
                }
                let edges = &selection.edges;
                let left = remove_faces(mesh, |_, face| face.edges().any(|edge| edges.contains(&edge)));
                mesh.loose_edges.extend(left);
                mesh.loose_edges.retain(|edge| !edges.contains(edge));
            }
            DeleteKind::Faces | DeleteKind::OnlyFaces => {
                if selection.faces.is_empty() {
                    return Err(OperationRefusal::NoFace);
                }
                let left = remove_faces(mesh, |key, _| selection.faces.contains(&key));
                if self.kind == DeleteKind::OnlyFaces {
                    mesh.loose_edges.extend(left);
                }
            }
        }
        mesh.drop_unused(selection.vertices.iter().copied());
        *selection = MeshSelection::none(selection.mode());
        Ok(())
    }
}

/// Takes some faces away, and gives the edges that are left without any.
fn remove_faces(mesh: &mut EditMesh, goes: impl Fn(FaceKey, &EditFace) -> bool) -> Vec<EdgeKey> {
    let mut sides = BTreeSet::new();
    mesh.faces.retain(|key, face| {
        let goes = goes(key, face);
        if goes {
            sides.extend(face.edges());
        }
        !goes
    });
    let kept = mesh.edges();
    sides
        .into_iter()
        .filter(|edge| !kept.contains_key(edge))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::grid;

    fn left(kind: DeleteKind) -> (usize, usize, usize) {
        let (mut mesh, vertices) = grid(3, 1);
        let middle = [1, 2, 5, 6].map(|vertex| vertices[vertex]);
        let mut selection = MeshSelection::of_vertices(&mesh, SelectionMode::Vertices, middle);
        Delete { kind }.apply(&mut mesh, &mut selection).expect("a loss");
        assert!(mesh.is_sound() && selection.is_empty());
        (mesh.vertices.len(), mesh.edges().len(), mesh.faces.len())
    }

    #[test]
    fn each_kind_takes_away_what_it_says() {
        assert_eq!(left(DeleteKind::Vertices), (4, 2, 0));
        assert_eq!(left(DeleteKind::Edges), (8, 6, 0));
        assert_eq!(left(DeleteKind::Faces), (8, 8, 2));
        assert_eq!(left(DeleteKind::OnlyFaces), (8, 10, 2));
    }

    #[test]
    fn nothing_is_taken_away_without_a_selection() {
        let (mut mesh, _) = grid(1, 1);
        for kind in DeleteKind::ALL {
            let mut nothing = MeshSelection::default();
            assert!(Delete { kind }.apply(&mut mesh, &mut nothing).is_err());
        }
        assert_eq!(mesh.faces.len(), 1);
    }
}
