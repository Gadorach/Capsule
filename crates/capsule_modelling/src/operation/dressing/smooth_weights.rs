use std::collections::BTreeMap;

use crate::mesh::EditMesh;
use crate::mesh::element::{VertexKey, VertexWeights};
use crate::mesh::selection::MeshSelection;
use crate::operation::OperationRefusal;

/// Share of the vertices around that a vertex takes each time.
const STEP: f32 = 0.5;

/// Makes the joints of the selected vertices closer to those of the vertices around them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmoothWeights {
    /// How many times it is done.
    pub rounds: u32,
}

impl Default for SmoothWeights {
    fn default() -> Self {
        Self { rounds: 1 }
    }
}

impl SmoothWeights {
    /// Changes the shares of the joints.
    ///
    /// # Errors
    /// Fails when nothing is selected.
    pub fn apply(self, mesh: &mut EditMesh, selection: &MeshSelection) -> Result<(), OperationRefusal> {
        if selection.vertices.is_empty() {
            return Err(OperationRefusal::NothingSelected);
        }
        let mut around: BTreeMap<VertexKey, Vec<VertexKey>> = BTreeMap::new();
        for edge in mesh.edges().keys() {
            for end in edge
                .ends()
                .into_iter()
                .filter(|end| selection.vertices.contains(end))
            {
                around.entry(end).or_default().push(edge.other(end));
            }
        }
        for _ in 0..self.rounds {
            let weights = |vertex: VertexKey| mesh.vertices[vertex].weights;
            let smooth = around.iter().map(|(vertex, others)| {
                let share = STEP / others.len() as f32;
                let others = others.iter().map(|other| (weights(*other), share));
                let own = [(weights(*vertex), 1.0 - STEP)];
                (*vertex, VertexWeights::blend(own.into_iter().chain(others)))
            });
            let smooth: Vec<_> = smooth.collect();
            for (vertex, weights) in smooth {
                mesh.vertices[vertex].weights = weights;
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
    fn a_vertex_takes_a_bit_of_those_around_it() {
        let (mut mesh, vertices) = grid(2, 2);
        mesh.vertices[vertices[4]].weights = VertexWeights::whole(1);
        let selection = MeshSelection::of_vertices(&mesh, SelectionMode::Vertices, [vertices[4]]);
        SmoothWeights::default()
            .apply(&mut mesh, &selection)
            .expect("a vertex");
        assert_eq!(mesh.vertices[vertices[4]].weights.of_joint(1), 0.5);
        SmoothWeights { rounds: 2 }
            .apply(&mut mesh, &selection)
            .expect("a vertex");
        assert_eq!(mesh.vertices[vertices[4]].weights.of_joint(0), 0.875);
        assert_eq!(mesh.vertices[vertices[1]].weights, VertexWeights::whole(0));
    }
}
