use std::sync::Arc;

use capsule_model::mesh::{CORNERS_PER_TRIANGLE, Mesh, Vertex};
use glam::{Affine3A, Vec3};

use super::SurfaceHit;
use crate::document::{ModelDocument, ModelPose};
use crate::view::{Bounds, SightRay};

/// Where the vertices of a model are at one moment.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PosedSurfaces {
    /// The places of the vertices of each surface.
    pub places: Vec<Vec<Vec3>>,
}

impl PosedSurfaces {
    /// Computes the places of the surfaces of a model, those that change shape keeping the first one.
    #[must_use]
    pub fn new(document: &ModelDocument, meshes: &[Arc<Mesh>], pose: &ModelPose) -> Self {
        let parts = document.parts.iter().zip(&pose.parts);
        let skins = parts.flat_map(|(part, pose)| {
            let joints = pose.joints.iter().zip(&part.joints);
            joints.map(|(place, joint)| *place * joint.joint.inverse_bind)
        });
        let skins: Vec<Affine3A> = skins.collect();
        let places = meshes.iter().map(|mesh| {
            let vertices = mesh.vertices.iter();
            vertices.map(|vertex| skinned(vertex, &skins)).collect()
        });
        Self {
            places: places.collect(),
        }
    }

    /// The box around some surfaces.
    #[must_use]
    pub fn bounds(&self, is_wanted: impl Fn(usize) -> bool) -> Option<Bounds> {
        let surfaces = self.places.iter().enumerate();
        let surfaces = surfaces.filter(|(surface, _)| is_wanted(*surface));
        Bounds::of(surfaces.flat_map(|(_, places)| places.iter().copied()))
    }

    /// The nearest triangle under a ray among those of the surfaces that are wanted, `meshes` being those of the model.
    #[must_use]
    pub fn hit(
        &self,
        meshes: &[Arc<Mesh>],
        ray: &SightRay,
        is_wanted: impl Fn(usize) -> bool,
    ) -> Option<SurfaceHit> {
        let mut nearest: Option<SurfaceHit> = None;
        let surfaces = meshes.iter().zip(&self.places).enumerate();
        for (surface, (mesh, places)) in surfaces.filter(|(surface, _)| is_wanted(*surface)) {
            let (triangles, _) = mesh.indices.as_chunks::<CORNERS_PER_TRIANGLE>();
            for (triangle, corners) in triangles.iter().enumerate() {
                let corner = |corner: usize| places.get(corners[corner] as usize).copied();
                let (Some(first), Some(second), Some(third)) = (corner(0), corner(1), corner(2)) else {
                    continue;
                };
                let Some(distance) = ray.triangle_distance([first, second, third]) else {
                    continue;
                };
                if nearest.is_none_or(|nearest| distance < nearest.distance) {
                    nearest = Some(SurfaceHit {
                        surface,
                        triangle,
                        distance,
                    });
                }
            }
        }
        nearest
    }
}

/// Where the joints take a vertex.
fn skinned(vertex: &Vertex, skins: &[Affine3A]) -> Vec3 {
    let joints = vertex.joints.iter().zip(vertex.weights);
    let carried = joints.filter(|(_, weight)| *weight > 0.0);
    let places = carried.filter_map(|(joint, weight)| {
        let skin = skins.get(usize::from(*joint))?;
        Some(skin.transform_point3(vertex.position) * weight)
    });
    places.sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::testing::two_parts;
    use crate::document::{ModelAssembly, PoseMoment};

    /// Two squares side by side and a third one at the place of the first, which has been moved by 10 towards Z.
    fn posed() -> (ModelAssembly, PosedSurfaces) {
        let document = two_parts();
        let mut assembly = ModelAssembly::default();
        assembly.follow(&document).expect("a model");
        let mut pose = ModelPose::new(&document, &PoseMoment::default());
        for joint in &mut pose.parts[1].joints {
            joint.translation.z += 10.0;
        }
        let posed = PosedSurfaces::new(&document, &assembly.meshes, &pose);
        (assembly, posed)
    }

    #[test]
    fn vertices_follow_their_joints() {
        let (_, posed) = posed();
        assert_eq!(posed.places[0][3], Vec3::X);
        assert_eq!(posed.places[2][3], Vec3::new(1.0, 0.0, 10.0));
        let bounds = posed.bounds(|surface| surface == 2).expect("a box");
        assert_eq!(bounds.minimum.z, 10.0);
    }

    #[test]
    fn the_nearest_surface_that_is_wanted_is_hit() {
        let (assembly, posed) = posed();
        let ray = SightRay {
            origin: Vec3::new(0.2, 0.7, 20.0),
            direction: Vec3::NEG_Z,
        };
        let hit = posed.hit(&assembly.meshes, &ray, |_| true).expect("a surface");
        assert_eq!((hit.surface, hit.triangle, hit.distance), (2, 0, 10.0));
        let hit = posed.hit(&assembly.meshes, &ray, |surface| surface == 0);
        assert_eq!(hit.map(|hit| hit.distance), Some(20.0));
        let beside = SightRay {
            origin: Vec3::new(5.0, 0.9, 20.0),
            ..ray
        };
        assert_eq!(posed.hit(&assembly.meshes, &beside, |_| true), None);
    }
}
