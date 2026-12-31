use std::collections::BTreeSet;

use glam::Vec3;

use super::ShapeKind;
use super::shape_model::ShapeModel;
use crate::mesh::EditMesh;
use crate::mesh::element::{EditFace, EditVertex, FaceCorner, VertexWeights};
use crate::mesh::selection::MeshSelection;
use crate::operation::facing::Shade;

/// Sides of a round shape, unless the player chooses.
const USUAL_SIDES: u32 = 16;
/// Largest angle between two faces of a shape that look round together, in degrees.
const ROUND: f32 = 40.0;

/// Adds a simple shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AddShape {
    /// The shape.
    pub kind: ShapeKind,
    /// Number of its sides, if it is round.
    pub sides: u32,
    /// Its middle.
    pub place: Vec3,
    /// Distance from its middle to its sides.
    pub size: f32,
    /// Its surface.
    pub surface: usize,
    /// The joint that carries it, by its position in the part.
    pub joint: u16,
}

impl Default for AddShape {
    fn default() -> Self {
        Self {
            kind: ShapeKind::default(),
            sides: USUAL_SIDES,
            place: Vec3::ZERO,
            size: 1.0,
            surface: 0,
            joint: 0,
        }
    }
}

impl AddShape {
    /// Adds the shape, and selects it.
    pub fn apply(&self, mesh: &mut EditMesh, selection: &mut MeshSelection) {
        let shape = ShapeModel::new(self.kind, self.sides as usize);
        let vertices: Vec<_> = shape
            .places
            .iter()
            .map(|place| {
                mesh.vertices.insert(EditVertex {
                    position: self.place + *place * self.size,
                    weights: VertexWeights::whole(self.joint),
                })
            })
            .collect();
        let faces = shape.faces.iter().filter_map(|corners| {
            let corners = corners.iter().map(|(corner, coordinates)| FaceCorner {
                coordinates: *coordinates,
                ..FaceCorner::new(vertices[*corner])
            });
            mesh.add_face(EditFace {
                surface: self.surface,
                corners: corners.collect(),
            })
        });
        let faces: BTreeSet<_> = faces.collect();
        *selection = MeshSelection::of_faces(mesh, selection.mode(), faces);
        // A shape that has just been added has faces.
        let _ = Shade { angle: ROUND }.apply(mesh, selection);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::grid;

    #[test]
    fn a_shape_is_added_next_to_what_is_there() {
        let (mut mesh, _) = grid(1, 1);
        let mut selection = MeshSelection::default();
        let shape = AddShape {
            kind: ShapeKind::Cylinder,
            place: Vec3::X * 10.0,
            size: 2.0,
            surface: 4,
            joint: 3,
            ..AddShape::default()
        };
        shape.apply(&mut mesh, &mut selection);
        assert_eq!((selection.faces.len(), selection.vertices.len()), (18, 32));
        assert!(mesh.is_sound());
        for vertex in &selection.vertices {
            assert_eq!(mesh.vertices[*vertex].weights, VertexWeights::whole(3));
            assert!((8.0..=12.0).contains(&mesh.place(*vertex).x));
        }
        for face in &selection.faces {
            assert_eq!(mesh.faces[*face].surface, 4);
            assert!(
                mesh.faces[*face]
                    .corners
                    .iter()
                    .all(|corner| corner.normal.is_normalized())
            );
        }
    }
}
