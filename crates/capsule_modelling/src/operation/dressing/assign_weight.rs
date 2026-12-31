use crate::mesh::EditMesh;
use crate::mesh::selection::MeshSelection;
use crate::operation::OperationRefusal;

/// Gives a joint a share of the selected vertices, the other joints that carry them sharing what is left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AssignWeight {
    /// The joint, by its position in the part.
    pub joint: u16,
    /// Its share.
    pub weight: f32,
}

impl AssignWeight {
    /// Changes the shares.
    ///
    /// # Errors
    /// Fails when nothing is selected.
    pub fn apply(self, mesh: &mut EditMesh, selection: &MeshSelection) -> Result<(), OperationRefusal> {
        if selection.vertices.is_empty() {
            return Err(OperationRefusal::NothingSelected);
        }
        for vertex in &selection.vertices {
            if let Some(vertex) = mesh.vertices.get_mut(*vertex) {
                vertex.weights = vertex.weights.with(self.joint, self.weight);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::grid;

    #[test]
    fn a_joint_carries_what_is_selected() {
        let (mut mesh, vertices) = grid(1, 1);
        let selection = MeshSelection::of_vertices(&mesh, SelectionMode::Vertices, [vertices[2]]);
        let assign = AssignWeight {
            joint: 4,
            weight: 0.25,
        };
        assign.apply(&mut mesh, &selection).expect("a vertex");
        assert_eq!(mesh.vertices[vertices[2]].weights.of_joint(4), 0.25);
        assert_eq!(mesh.vertices[vertices[0]].weights.of_joint(4), 0.0);
    }
}
