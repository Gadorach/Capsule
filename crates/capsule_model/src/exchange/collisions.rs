use super::{ExchangeJoints, ExchangeScene};
use crate::DecodeError;
use crate::collision::{CollisionMesh, CollisionTriangle};
use crate::mesh::CORNERS_PER_TRIANGLE;

impl ExchangeScene {
    /// Every surface of the file as something units collide with.
    pub(crate) fn collisions(&self) -> Result<CollisionMesh, DecodeError> {
        let joints = ExchangeJoints::new(&self.nodes);
        let meshes = self.meshes(&joints);
        let triangles = meshes.iter().flat_map(|mesh| {
            let triangles = mesh.indices.as_chunks::<CORNERS_PER_TRIANGLE>().0;
            triangles.iter().filter_map(|corners| {
                let corners = corners.map(|corner| mesh.vertices[corner as usize].position);
                // The corners of a model turn clockwise seen from the front.
                let normal = (corners[2] - corners[0])
                    .cross(corners[1] - corners[0])
                    .try_normalize()?;
                Some(CollisionTriangle { corners, normal })
            })
        });
        let triangles: Vec<_> = triangles.collect();
        if triangles.is_empty() {
            return Err(DecodeError::MissingSurface);
        }
        Ok(CollisionMesh::new(triangles))
    }
}
