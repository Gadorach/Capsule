use std::sync::Arc;

use glam::{Affine3A, Vec3};

use super::{ExchangeCorner, ExchangeJoints, ExchangeMaterial, ExchangeScene, ExchangeSurface};
use crate::DecodeError;
use crate::light::{LightKind, SceneLight};
use crate::mesh::{CORNERS_PER_TRIANGLE, JOINTS_PER_VERTEX, Mesh, MeshShapes, Vertex};
use crate::model::Model;
use crate::skeleton::Skeleton;
use crate::source::SourceFile;

const AMBIENT_LIGHT: f32 = 0.45;
/// Strength of a light that is as bright as its colour.
const FULL_STRENGTH: f32 = 1.0;

impl ExchangeScene {
    /// The whole file as a model.
    pub(crate) fn model(&self, file: &SourceFile<'_>) -> Result<Model, DecodeError> {
        let joints = ExchangeJoints::new(&self.nodes);
        let plain = ExchangeMaterial::default();
        // The last material is the one of the surfaces that have none.
        let materials = self.materials.iter().chain([&plain]).enumerate();
        let materials = materials.map(|(index, material)| {
            let mut surfaces = self.surfaces.iter();
            material
                .material(surfaces.any(|surface| surface.is_coloured && self.material_of(surface) == index))
        });
        let textures = self.pictures.iter().map(|picture| picture.decode(file));
        Ok(Model {
            fog: None,
            meshes: self.meshes(&joints),
            materials: materials.collect(),
            textures: textures.collect::<Result<_, _>>()?,
            lights: self.scene_lights(&joints),
            part_count: joints.part_count,
            skeleton: Arc::new(Skeleton {
                slots: (0..joints.joints.len()).collect(),
                joints: joints.joints,
            }),
        })
    }

    /// The surfaces as they are at rest.
    pub(super) fn meshes(&self, joints: &ExchangeJoints) -> Vec<Mesh> {
        let surfaces = self.surfaces.iter();
        surfaces
            .filter_map(|surface| self.mesh(surface, joints))
            .collect()
    }

    /// Position of the material of a surface among those of the model.
    fn material_of(&self, surface: &ExchangeSurface) -> usize {
        surface.material.unwrap_or(self.materials.len())
    }

    fn mesh(&self, surface: &ExchangeSurface, joints: &ExchangeJoints) -> Option<Mesh> {
        let holder = surface.bindings.first()?;
        let joint = joints.place(holder.node)?;
        let bindings: Vec<(u16, Affine3A)> = (surface.bindings.iter())
            .map(|binding| {
                let place = joints.place(binding.node).unwrap_or(joint);
                let placement = joints.rest[binding.node] * binding.placement;
                (u16::try_from(place).unwrap_or_default(), placement)
            })
            .collect();
        let normals = smooth_normals(surface);
        let vertices = surface.corners.iter().zip(normals);
        let vertices = vertices.map(|(corner, smooth)| vertex(corner, smooth, &bindings));
        // A surface seen in a mirror turns the other way.
        let is_mirrored = bindings[0].1.matrix3.determinant() < 0.0;
        let triangles = surface.indices.as_chunks::<CORNERS_PER_TRIANGLE>().0.iter();
        let material = surface.material.and_then(|material| self.materials.get(material));
        Some(Mesh {
            part: joints.joints[joint].part,
            joint,
            material: self.material_of(surface),
            culling: material.map_or(ExchangeMaterial::default().culling(), ExchangeMaterial::culling),
            vertices: vertices.collect(),
            shapes: MeshShapes::default(),
            // The corners of the engine turn clockwise.
            indices: triangles
                .flat_map(|&[first, second, third]| {
                    if is_mirrored {
                        [first, second, third]
                    } else {
                        [first, third, second]
                    }
                })
                .collect(),
        })
    }

    /// The lights, all of them being weakened when one is brighter than its colour.
    fn scene_lights(&self, joints: &ExchangeJoints) -> Vec<SceneLight> {
        if self.lights.is_empty() {
            return Vec::new();
        }
        let strengths = self.lights.iter().map(|light| light.intensity);
        let strongest = strengths.fold(FULL_STRENGTH, f32::max);
        let lights = self.lights.iter().map(|light| {
            let direction = joints.rest[light.node].transform_vector3(light.direction);
            SceneLight {
                colour: light.colour * (light.intensity / strongest),
                kind: LightKind::Directional {
                    towards: -direction.normalize_or(Vec3::NEG_Y),
                },
                has_specular: true,
            }
        });
        // No light of the file comes from everywhere: without one, the shadows would be black.
        let ambient = SceneLight {
            colour: Vec3::splat(AMBIENT_LIGHT),
            kind: LightKind::Ambient,
            has_specular: false,
        };
        lights.chain([ambient]).collect()
    }
}

/// A corner placed as the model is at rest, `smooth` being its normal when it has none.
fn vertex(corner: &ExchangeCorner, smooth: Vec3, bindings: &[(u16, Affine3A)]) -> Vertex {
    let mut vertex = Vertex {
        position: Vec3::ZERO,
        normal: Vec3::ZERO,
        coordinates: corner.coordinates,
        colour: corner.colour,
        joints: [0; JOINTS_PER_VERTEX],
        weights: corner.weights,
    };
    let normal = corner.normal.unwrap_or(smooth);
    for (influence, &weight) in corner.weights.iter().enumerate() {
        let binding = usize::from(corner.bindings[influence]);
        let Some((joint, placement)) = bindings.get(binding) else {
            continue;
        };
        vertex.joints[influence] = *joint;
        vertex.position += placement.transform_point3(corner.position) * weight;
        vertex.normal += placement.matrix3.inverse().transpose() * normal * weight;
    }
    vertex.normal = vertex.normal.normalize_or(Vec3::Y);
    vertex
}

/// For each corner of a surface, the mean direction of the triangles it is in.
fn smooth_normals(surface: &ExchangeSurface) -> Vec<Vec3> {
    let corners = &surface.corners;
    let mut normals = vec![Vec3::ZERO; corners.len()];
    if corners.iter().all(|corner| corner.normal.is_some()) {
        return normals;
    }
    for triangle in surface.indices.as_chunks::<CORNERS_PER_TRIANGLE>().0 {
        let triangle = triangle.map(|corner| corner as usize);
        let [first, second, third] = triangle.map(|corner| corners[corner].position);
        let normal = (second - first).cross(third - first);
        for corner in triangle {
            normals[corner] += normal;
        }
    }
    normals
}

#[cfg(test)]
mod tests {
    use glam::{Quat, Vec2, Vec4};

    use super::*;
    use crate::exchange::{ExchangeLight, ExchangeNode, SurfaceBinding};
    use crate::material::ColourSource;

    fn node(scale: Vec3) -> ExchangeNode {
        ExchangeNode {
            name: None,
            parent: None,
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale,
            is_holder: false,
        }
    }

    /// A triangle that lies flat and faces up, without any normal, held by a node of some size.
    fn scene(scale: Vec3) -> ExchangeScene {
        let corner = |position| ExchangeCorner {
            position,
            normal: None,
            coordinates: Vec2::ZERO,
            colour: Vec4::ONE,
            bindings: [0; _],
            weights: ExchangeCorner::WHOLE_WEIGHT,
        };
        ExchangeScene {
            nodes: vec![node(scale)],
            surfaces: vec![ExchangeSurface {
                name: None,
                material: None,
                corners: [Vec3::ZERO, Vec3::Z, Vec3::X].map(corner).into(),
                indices: vec![0, 1, 2],
                bindings: vec![SurfaceBinding {
                    node: 0,
                    placement: Affine3A::IDENTITY,
                }],
                is_coloured: true,
            }],
            ..ExchangeScene::default()
        }
    }

    fn model(scene: &ExchangeScene) -> Model {
        scene.model(&SourceFile::alone(&[])).expect("a model")
    }

    #[test]
    fn a_mirrored_surface_still_faces_the_same_way() {
        let [plain, mirrored] = [1.0, -1.0].map(|side| model(&scene(Vec3::new(side, 1.0, 1.0))));
        assert_eq!(plain.meshes[0].indices, [0, 2, 1]);
        assert_eq!(mirrored.meshes[0].indices, [0, 1, 2]);
        for model in [&plain, &mirrored] {
            assert_eq!(model.meshes[0].vertices[0].normal, Vec3::Y);
        }
    }

    #[test]
    fn a_surface_without_a_material_has_a_plain_one() {
        let model = model(&scene(Vec3::ONE));
        let material = &model.materials[model.meshes[0].material];
        assert_eq!((material.diffuse, material.layers.len()), (Vec3::ONE, 0));
        assert_eq!(material.colour_source, ColourSource::Both);
    }

    #[test]
    fn a_light_is_never_brighter_than_its_colour() {
        let light = |intensity| ExchangeLight {
            node: 0,
            direction: Vec3::NEG_Y,
            colour: Vec3::ONE,
            intensity,
        };
        let colours = |strengths: [f32; 2]| -> Vec<f32> {
            let scene = ExchangeScene {
                nodes: vec![node(Vec3::ONE)],
                lights: strengths.map(light).into(),
                ..ExchangeScene::default()
            };
            model(&scene).lights.iter().map(|light| light.colour.x).collect()
        };
        assert_eq!(colours([0.5, 0.25]), [0.5, 0.25, AMBIENT_LIGHT]);
        assert_eq!(colours([800.0, 200.0]), [1.0, 0.25, AMBIENT_LIGHT]);
    }
}
