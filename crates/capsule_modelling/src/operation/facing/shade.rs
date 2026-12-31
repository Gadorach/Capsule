use std::collections::BTreeMap;

use crate::mesh::EditMesh;
use crate::mesh::element::{FaceKey, VertexKey};
use crate::mesh::selection::MeshSelection;
use crate::operation::OperationRefusal;
use crate::operation::support::shape;

/// Lights the selected faces as if they were round, except where the angle between them is too large.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shade {
    /// Largest angle between two faces that look round together, in degrees, 0 leaving every face flat.
    pub angle: f32,
}

impl Shade {
    /// Every face is flat.
    pub const FLAT: Self = Self { angle: 0.0 };
    /// Every angle is round.
    pub const SMOOTH: Self = Self { angle: 180.0 };

    /// Changes the normals of the faces.
    ///
    /// # Errors
    /// Fails when no face is selected.
    pub fn apply(self, mesh: &mut EditMesh, selection: &MeshSelection) -> Result<(), OperationRefusal> {
        if selection.faces.is_empty() {
            return Err(OperationRefusal::NoFace);
        }
        let mut around: BTreeMap<VertexKey, Vec<(FaceKey, usize)>> = BTreeMap::new();
        for key in &selection.faces {
            let vertices = mesh.faces.get(*key).into_iter().flat_map(|face| face.vertices());
            for (corner, vertex) in vertices.enumerate() {
                around.entry(vertex).or_default().push((*key, corner));
            }
        }
        let looks = selection
            .faces
            .iter()
            .map(|face| (*face, mesh.polygon(*face).normal()));
        let looks: BTreeMap<_, _> = looks.collect();
        let least = self.angle.to_radians().cos();
        let mut normals = Vec::new();
        for corners in around.values() {
            for own in corners {
                let look = looks[&own.0];
                let is_near = |other: &&(FaceKey, usize)| {
                    *other == own || (self.angle > 0.0 && looks[&other.0].dot(look) >= least)
                };
                let near: Vec<_> = corners.iter().filter(is_near).copied().collect();
                normals.push((*own, shape(mesh, &near)));
            }
        }
        for ((face, corner), normal) in normals {
            let corner = mesh
                .faces
                .get_mut(face)
                .and_then(|face| face.corners.get_mut(corner));
            if let Some(corner) = corner {
                corner.normal = normal;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::cube;

    fn shaded(shade: Shade) -> EditMesh {
        let mut mesh = cube();
        let selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        shade.apply(&mut mesh, &selection).expect("faces");
        mesh
    }

    #[test]
    fn a_smooth_cube_is_lit_as_a_ball() {
        let mesh = shaded(Shade::SMOOTH);
        for corner in mesh.faces.values().flat_map(|face| &face.corners) {
            let outside = mesh.place(corner.vertex).normalize();
            assert!(corner.normal.abs_diff_eq(outside, 1e-5));
        }
    }

    #[test]
    fn a_sharp_angle_stays_sharp() {
        for shade in [Shade::FLAT, Shade { angle: 60.0 }] {
            let mesh = shaded(shade);
            for (key, face) in &mesh.faces {
                let look = mesh.polygon(key).normal();
                assert!(
                    face.corners
                        .iter()
                        .all(|corner| corner.normal.abs_diff_eq(look, 1e-6))
                );
            }
        }
    }
}
