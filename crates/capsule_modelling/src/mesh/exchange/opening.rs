use capsule_model::edit::{SourceVertex, SurfaceEdit, SurfaceEditError, SurfaceSource};
use capsule_model::mesh::Vertex;

use super::weld_reach::WeldReach;
use super::welding::Welding;
use crate::mesh::EditMesh;
use crate::mesh::element::{CornerOrigin, EditFace, EditVertex, FaceCorner, VertexWeights};

/// A surface of a part, with what has already been changed in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpenedSurface<'a> {
    /// Its position in the model.
    pub surface: usize,
    /// The surface as its file has it.
    pub source: SurfaceSource<'a>,
    /// What has been changed in it.
    pub edit: &'a SurfaceEdit,
}

impl EditMesh {
    /// The geometry of a part, given its surfaces.
    ///
    /// # Errors
    /// Fails when the changes do not fit the surfaces.
    pub fn open(surfaces: &[OpenedSurface]) -> Result<Self, SurfaceEditError> {
        let vertices = surfaces.iter().map(|opened| opened.edit.vertices(&opened.source));
        let vertices = vertices.collect::<Result<Vec<_>, _>>()?;
        let places = vertices.iter().flatten().map(|vertex| vertex.position);
        let mut welding = Welding::new(WeldReach::of(places));
        let mut mesh = Self::default();
        for (opened, vertices) in surfaces.iter().zip(&vertices) {
            let first_joint = opened.source.first_joint;
            let mut corner = |position: u32| {
                let vertex = vertices.get(position as usize);
                let vertex = vertex.ok_or(SurfaceEditError::MissingCorner { corner: position })?;
                Ok(FaceCorner {
                    vertex: welding.vertex(&mut mesh.vertices, edited(vertex, first_joint)),
                    normal: vertex.normal,
                    coordinates: vertex.coordinates,
                    colour: vertex.colour,
                    origin: opened.origin(position),
                })
            };
            let mut faces = Vec::new();
            for (_, corners) in opened.edit.kept(opened.source.mesh)? {
                faces.push(
                    corners
                        .into_iter()
                        .map(&mut corner)
                        .collect::<Result<Vec<_>, _>>()?,
                );
            }
            for face in &opened.edit.faces {
                faces.push(
                    face.iter()
                        .copied()
                        .map(&mut corner)
                        .collect::<Result<Vec<_>, _>>()?,
                );
            }
            for corners in faces {
                mesh.add_face(EditFace {
                    surface: opened.surface,
                    corners,
                });
            }
        }
        let vertices: Vec<_> = mesh.vertices.keys().collect();
        mesh.drop_unused(vertices);
        Ok(mesh)
    }
}

impl OpenedSurface<'_> {
    /// What the vertex at a position comes from.
    fn origin(&self, position: u32) -> CornerOrigin {
        let kept = self.source.mesh.vertices.len();
        match (position as usize).checked_sub(kept) {
            None => CornerOrigin::Copy(SourceVertex {
                surface: u32::try_from(self.surface).unwrap_or(u32::MAX),
                vertex: position,
            }),
            Some(added) => {
                let sources = self.edit.added.get(added);
                let sources = sources.into_iter().flat_map(|added| &added.sources);
                let sources = sources.map(|(source, share)| (CornerOrigin::Copy(*source), *share));
                let sources: Vec<_> = sources.collect();
                CornerOrigin::blend(sources.iter().map(|(origin, share)| (origin, *share)))
            }
        }
    }
}

/// The place of a vertex, with the joints that carry it given by their positions in its part.
pub(super) fn edited(vertex: &Vertex, first_joint: usize) -> EditVertex {
    let first_joint = u16::try_from(first_joint).unwrap_or(u16::MAX);
    EditVertex {
        position: vertex.position,
        weights: VertexWeights::from_stored(vertex.joints, vertex.weights)
            .moved(|joint| joint.saturating_sub(first_joint)),
    }
}
