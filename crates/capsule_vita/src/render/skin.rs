//! Prepare the fighter's fixed-function draw data once per appearance.
//! A rigid mesh uses one joint matrix and GPU buffers. For flexible meshes
//! only distinct corners need to be transformed and uploaded each frame.
use super::{Batch, Vertex};
use capsule_model::mesh::Mesh;
use glam::{Affine3A, Vec3};

pub(super) enum Skin {
    Rigid(u16),
    Flexible(Vec<Source>),
    Reflected(Vec<u16>),
}

// Most corners in a flexible mesh still follow just one joint. Only
// blended corners need to read the full vertex and its four weights.
pub(super) struct Source {
    position: Vec3,
    joint: u16,
    original: u16,
}

fn rigid_joint(mesh: &Mesh, joint_count: usize) -> Option<u16> {
    let id = mesh.vertices.first()?.joints[0];
    ((id as usize) < joint_count
        && mesh
            .vertices
            .iter()
            .all(|v| v.weights[0] == 1. && v.joints[0] == id))
    .then_some(id)
}

impl Skin {
    pub(super) fn reflected(batch: &mut Batch, mesh: &Mesh) -> Self {
        let mut originals = Vec::new();
        super::compact_vertices(
            &mut batch.vertices,
            &mut batch.indices,
            |i| {
                let v = &mesh.vertices[i as usize];
                (
                    v.joints,
                    v.weights.map(f32::to_bits),
                    v.normal.to_array().map(f32::to_bits),
                )
            },
            |i| originals.push(i),
        );
        Self::Reflected(originals)
    }
    // The menu loader runs without a GL context. Rigid batches remain
    // drawable from client memory until the display thread uploads them.
    pub(super) fn for_display(batch: &mut Batch, mesh: &Mesh, count: usize) -> Self {
        if batch.part == 0
            && let Some(id) = rigid_joint(mesh, count)
        {
            return Self::Rigid(id);
        }
        Self::compact(batch, mesh)
    }

    pub(super) fn prepare(batch: &mut Batch, mesh: &Mesh, joint_count: usize) -> Self {
        if batch.part == 0
            && let Some(id) = rigid_joint(mesh, joint_count)
        {
            batch.make_static();
            if batch.gpu.is_some() {
                return Self::Rigid(id);
            }
        }
        Self::compact(batch, mesh)
    }

    fn compact(batch: &mut Batch, mesh: &Mesh) -> Self {
        let mut sources = Vec::new();
        super::compact_vertices(
            &mut batch.vertices,
            &mut batch.indices,
            |i| {
                let src = &mesh.vertices[i as usize];
                (src.joints, src.weights.map(f32::to_bits))
            },
            |original| {
                let src = &mesh.vertices[original as usize];
                sources.push(Source {
                    position: src.position,
                    joint: if src.weights[0] == 1. {
                        src.joints[0]
                    } else {
                        u16::MAX
                    },
                    original,
                });
            },
        );
        Self::Flexible(sources)
    }

    pub(super) fn joint(&self) -> Option<u16> {
        match self {
            Self::Rigid(id) => Some(*id),
            Self::Flexible(_) | Self::Reflected(_) => None,
        }
    }

    pub(super) fn update(
        &self,
        vertices: &mut [Vertex],
        mesh: &Mesh,
        joints: &[Affine3A],
        camera: &glam::Mat4,
    ) {
        if let Self::Reflected(originals) = self {
            let right = camera.row(0).truncate().normalize_or_zero();
            let up = camera.row(1).truncate().normalize_or_zero();
            for (dst, &id) in vertices.iter_mut().zip(originals) {
                let v = &mesh.vertices[id as usize];
                let mut world = Vec3::ZERO;
                let mut normal = Vec3::ZERO;
                for (&joint, &weight) in v.joints.iter().zip(&v.weights) {
                    if weight != 0.
                        && let Some(m) = joints.get(joint as usize)
                    {
                        world += m.transform_point3(v.position) * weight;
                        normal += m.transform_vector3(v.normal) * weight;
                    }
                }
                let n = normal.normalize_or_zero();
                dst.xyz = world.into();
                dst.uv = [0.5 + 0.5 * n.dot(right), 0.5 - 0.5 * n.dot(up)];
            }
            return;
        }
        let Self::Flexible(sources) = self else { return };
        for (out, source) in vertices.iter_mut().zip(sources) {
            if source.joint != u16::MAX
                && let Some(joint) = joints.get(source.joint as usize)
            {
                out.xyz = joint.transform_point3(source.position).into();
                continue;
            }
            let v = &mesh.vertices[source.original as usize];
            let mut world = Vec3::ZERO;
            for (&id, &weight) in v.joints.iter().zip(&v.weights) {
                if weight != 0.
                    && let Some(joint) = joints.get(id as usize)
                {
                    world += joint.transform_point3(v.position) * weight;
                }
            }
            out.xyz = world.into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point() -> capsule_model::mesh::Vertex {
        capsule_model::mesh::Vertex {
            position: Vec3::X,
            normal: Vec3::Y,
            coordinates: glam::Vec2::ZERO,
            colour: glam::Vec4::ONE,
            joints: [0, 1, 0, 0],
            weights: [1., 0., 0., 0.],
        }
    }

    #[test]
    fn reflected_corners_follow_joint_turn_and_preserve_opposite_normals() {
        let mut mesh = Mesh {
            vertices: vec![point(); 3],
            ..Default::default()
        };
        mesh.vertices[0].normal = Vec3::Z;
        mesh.vertices[1].normal = -Vec3::Z;
        let mut batch = Batch {
            vertices: vec![
                Vertex {
                    xyz: Vec3::X.into(),
                    uv: [0.5; 2],
                    colour: [255; 4]
                };
                3
            ],
            indices: vec![0, 1, 2],
            ..Default::default()
        };
        let skin = Skin::reflected(&mut batch, &mesh);
        assert_eq!(batch.vertices.len(), 3);
        skin.update(
            &mut batch.vertices,
            &mesh,
            &[Affine3A::from_rotation_y(std::f32::consts::FRAC_PI_2)],
            &glam::Mat4::IDENTITY,
        );
        assert!(batch.vertices[0].uv[0] > 0.99 && batch.vertices[1].uv[0] < 0.01);
        assert!(batch.vertices[2].uv[1] < 0.01);
    }

    #[test]
    fn rigid_requires_one_valid_joint_for_the_whole_mesh() {
        let mut mesh = Mesh {
            vertices: vec![point(); 3],
            ..Default::default()
        };
        assert_eq!(rigid_joint(&mesh, 1), Some(0));
        assert_eq!(rigid_joint(&mesh, 0), None);
        mesh.vertices[2].weights = [0.5, 0.5, 0., 0.];
        assert_eq!(rigid_joint(&mesh, 2), None);
        mesh.vertices[2] = point();
        mesh.vertices[2].joints[0] = 1;
        assert_eq!(rigid_joint(&mesh, 2), None);
    }

    #[test]
    fn shared_corners_keep_seams_and_skinning_weights() {
        let mut mesh = Mesh {
            vertices: vec![point(); 5],
            ..Default::default()
        };
        mesh.vertices[4].weights = [0.25, 0.75, 0., 0.];
        let vertex = Vertex {
            xyz: Vec3::X.into(),
            uv: [0.; 2],
            colour: [255; 4],
        };
        let mut batch = Batch {
            vertices: vec![vertex; 5],
            indices: vec![0, 2, 3, 1, 4, 2],
            ..Default::default()
        };
        batch.vertices[2].uv[1] = 1.;
        batch.vertices[3].colour[3] = 127;
        let skin = Skin::compact(&mut batch, &mesh);
        assert_eq!(batch.indices, [0, 1, 2, 0, 3, 1]);
        assert_eq!(batch.vertices.len(), 4);
        for lift in [4., 8.] {
            skin.update(
                &mut batch.vertices,
                &mesh,
                &[Affine3A::IDENTITY, Affine3A::from_translation(Vec3::Y * lift)],
                &glam::Mat4::IDENTITY,
            );
            assert_eq!(batch.vertices[0].xyz, [1., 0., 0.]);
            assert_eq!(batch.vertices[3].xyz, [1., lift * 0.75, 0.]);
            assert_eq!(batch.vertices[1].uv, [0., 1.]);
            assert_eq!(batch.vertices[2].colour[3], 127);
        }
    }
}
