use glam::{Affine3A, Vec3};

use super::adding::AddShape;
use super::building::{Bridge, Duplicate, Extrude, Fill, Inset};
use super::cutting::{JoinTriangles, LoopCut, Subdivide, Triangulate};
use super::dressing::{AssignWeight, ProjectImage, ProjectionKind, SmoothWeights};
use super::facing::{Flip, Recalculate, Shade};
use super::removing::{Delete, Dissolve, Merge};
use super::{MoveVertices, OperationRefusal};
use crate::mesh::EditMesh;
use crate::mesh::selection::MeshSelection;

/// Something done to the geometry that is selected, which can be done again with other values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MeshOperation {
    /// Moves, turns or resizes it.
    Move(MoveVertices),
    /// Adds faces between it and a copy of it, which goes further.
    Extrude(Extrude, MoveVertices),
    /// Adds a border inside faces.
    Inset(Inset),
    /// Adds a face between vertices.
    Fill(Fill),
    /// Adds faces between two lines of edges.
    Bridge(Bridge),
    /// Adds a copy of it, which goes further.
    Duplicate(Duplicate, MoveVertices),
    /// Takes it away.
    Delete(Delete),
    /// Takes it away without leaving a hole.
    Dissolve(Dissolve),
    /// Makes a single vertex of several ones.
    Merge(Merge),
    /// Cuts edges into equal parts.
    Subdivide(Subdivide),
    /// Cuts a ring of faces.
    CutLoop(LoopCut),
    /// Cuts faces into triangles.
    Triangulate(Triangulate),
    /// Makes faces with four sides of triangles.
    JoinTriangles(JoinTriangles),
    /// Makes faces look the other way.
    Flip(Flip),
    /// Makes faces look outside.
    Recalculate(Recalculate),
    /// Lights faces as flat or as round ones.
    Shade(Shade),
    /// Adds a simple shape.
    AddShape(AddShape),
    /// Puts the image on faces again.
    ProjectImage(ProjectImage),
    /// Gives a joint a share of vertices.
    AssignWeight(AssignWeight),
    /// Makes the joints of vertices closer to those of their neighbours.
    SmoothWeights(SmoothWeights),
}

impl MeshOperation {
    /// The same operation seen from somewhere else, `there` going from here to there.
    #[must_use]
    pub fn seen_from(&self, there: Affine3A) -> Self {
        let turned = |direction: Vec3| there.transform_vector3(direction).normalize_or_zero();
        match *self {
            Self::Move(moved) => Self::Move(moved.seen_from(there)),
            Self::Extrude(extrude, moved) => Self::Extrude(extrude, moved.seen_from(there)),
            Self::Duplicate(duplicate, moved) => Self::Duplicate(duplicate, moved.seen_from(there)),
            Self::Fill(fill) => Self::Fill(Fill {
                front: turned(fill.front),
                ..fill
            }),
            Self::Bridge(bridge) => Self::Bridge(Bridge {
                front: turned(bridge.front),
                ..bridge
            }),
            Self::AddShape(shape) => Self::AddShape(AddShape {
                place: there.transform_point3(shape.place),
                ..shape
            }),
            Self::ProjectImage(ProjectImage {
                kind: ProjectionKind::View(turn),
            }) => {
                let (_, there, _) = there.to_scale_rotation_translation();
                Self::ProjectImage(ProjectImage {
                    kind: ProjectionKind::View(there * turn),
                })
            }
            same @ (Self::Inset(_)
            | Self::Delete(_)
            | Self::Dissolve(_)
            | Self::Merge(_)
            | Self::Subdivide(_)
            | Self::CutLoop(_)
            | Self::Triangulate(_)
            | Self::JoinTriangles(_)
            | Self::Flip(_)
            | Self::Recalculate(_)
            | Self::Shade(_)
            | Self::ProjectImage(_)
            | Self::AssignWeight(_)
            | Self::SmoothWeights(_)) => same,
        }
    }

    /// Does it, and selects what it has made.
    ///
    /// # Errors
    /// Fails when it cannot be done to what is selected, which has not changed then.
    pub fn apply(&self, mesh: &mut EditMesh, selection: &mut MeshSelection) -> Result<(), OperationRefusal> {
        match self {
            Self::Move(moved) => moved.apply(mesh, selection),
            Self::Extrude(extrude, moved) => {
                extrude.apply(mesh, selection)?;
                moved.apply(mesh, selection)
            }
            Self::Inset(inset) => inset.apply(mesh, selection),
            Self::Fill(fill) => fill.apply(mesh, selection),
            Self::Bridge(bridge) => bridge.apply(mesh, selection),
            Self::Duplicate(duplicate, moved) => {
                duplicate.apply(mesh, selection)?;
                moved.apply(mesh, selection)
            }
            Self::Delete(delete) => delete.apply(mesh, selection),
            Self::Dissolve(dissolve) => dissolve.apply(mesh, selection),
            Self::Merge(merge) => merge.apply(mesh, selection),
            Self::Subdivide(subdivide) => subdivide.apply(mesh, selection),
            Self::CutLoop(cut) => cut.apply(mesh, selection),
            Self::Triangulate(triangulate) => triangulate.apply(mesh, selection),
            Self::JoinTriangles(join) => join.apply(mesh, selection),
            Self::Flip(flip) => flip.apply(mesh, selection),
            Self::Recalculate(recalculate) => recalculate.apply(mesh, selection),
            Self::Shade(shade) => shade.apply(mesh, selection),
            Self::AddShape(shape) => {
                shape.apply(mesh, selection);
                Ok(())
            }
            Self::ProjectImage(project) => project.apply(mesh, selection),
            Self::AssignWeight(assign) => assign.apply(mesh, selection),
            Self::SmoothWeights(smooth) => smooth.apply(mesh, selection),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::cube;
    use crate::operation::removing::{DeleteKind, MergeKind};
    use crate::transform::TransformStep;

    /// Every operation leaves a sound geometry on a cube, whatever is selected.
    #[test]
    fn nothing_breaks_the_geometry() {
        let further = MoveVertices {
            step: TransformStep {
                translation: Vec3::new(0.3, 0.7, 0.1),
                ..TransformStep::default()
            },
            ..MoveVertices::default()
        };
        let operations = [
            MeshOperation::Move(further),
            MeshOperation::Extrude(Extrude::default(), further),
            MeshOperation::Inset(Inset {
                thickness: 0.2,
                depth: 0.1,
                is_each_face: false,
            }),
            MeshOperation::Fill(Fill::default()),
            MeshOperation::Bridge(Bridge::default()),
            MeshOperation::Duplicate(Duplicate, further),
            MeshOperation::Delete(Delete {
                kind: DeleteKind::OnlyFaces,
            }),
            MeshOperation::Dissolve(Dissolve),
            MeshOperation::Merge(Merge {
                kind: MergeKind::Each,
            }),
            MeshOperation::Merge(Merge {
                kind: MergeKind::Distance(2.1),
            }),
            MeshOperation::Subdivide(Subdivide { cuts: 3 }),
            MeshOperation::Triangulate(Triangulate),
            MeshOperation::JoinTriangles(JoinTriangles::default()),
            MeshOperation::Flip(Flip),
            MeshOperation::Recalculate(Recalculate::default()),
            MeshOperation::Shade(Shade::SMOOTH),
            MeshOperation::AddShape(AddShape::default()),
        ];
        let modes = [
            SelectionMode::Vertices,
            SelectionMode::Edges,
            SelectionMode::Faces,
        ];
        for first in &operations {
            for second in &operations {
                for (mode, step) in modes
                    .into_iter()
                    .flat_map(|mode| [(mode, 1), (mode, 2), (mode, 3)])
                {
                    let mut mesh = cube();
                    let vertices: Vec<_> = mesh.vertices.keys().step_by(step).collect();
                    let mut selection = MeshSelection::of_vertices(&mesh, mode, vertices);
                    let _ = first.apply(&mut mesh, &mut selection);
                    assert!(mesh.is_sound(), "{first:?} {mode:?} {step}");
                    let _ = second.apply(&mut mesh, &mut selection);
                    assert!(mesh.is_sound(), "{first:?} then {second:?} {mode:?} {step}");
                    let mut settled = selection.clone();
                    settled.settle(&mesh);
                    assert_eq!(settled, selection, "{first:?} then {second:?} {mode:?} {step}");
                }
            }
        }
    }
}
