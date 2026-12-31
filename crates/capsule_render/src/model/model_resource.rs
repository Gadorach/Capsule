use capsule_model::material::Material;
use capsule_model::mesh::Mesh;
use capsule_model::model::Model;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{Buffer, BufferUsages};

use super::{DrawCall, GpuVertex, MaterialUniform, ModelStore, StoredMaterial, StoredPicture};
use crate::device::GraphicsDevice;
use crate::pipeline::PipelineKey;

/// A model stored in the graphics card.
#[derive(Debug)]
pub struct ModelResource {
    pub(crate) vertices: Buffer,
    pub(crate) indices: Buffer,
    pub(crate) materials: Vec<StoredMaterial>,
    pub(crate) pictures: Vec<StoredPicture>,
    pub(crate) draws: Vec<DrawCall>,
}

impl ModelResource {
    pub(super) fn new(store: &ModelStore, model: &Model) -> Self {
        let graphics = &store.graphics;
        let pictures: Vec<_> = model
            .textures
            .iter()
            .map(|image| store.store_picture(image))
            .collect();
        let materials = Self::bind_materials(store, &model.materials, &pictures);
        let meshes = model.meshes.iter().map(Some);
        Self {
            materials,
            pictures,
            ..Self::with_meshes(graphics, meshes, &model.materials)
        }
    }

    /// Stores materials that show some pictures.
    pub(super) fn bind_materials(
        store: &ModelStore,
        materials: &[Material],
        pictures: &[StoredPicture],
    ) -> Vec<StoredMaterial> {
        let materials = materials.iter().map(|material| {
            let uniform = MaterialUniform::from(material);
            let uniform = store_buffer(
                &store.graphics,
                "material",
                bytemuck::bytes_of(&uniform),
                BufferUsages::UNIFORM,
            );
            store.bind(material, uniform.as_entire_binding(), pictures)
        });
        materials.collect()
    }

    /// Stores meshes alone, those that are nothing being skipped without changing the position of the others.
    pub(super) fn with_meshes<'a>(
        graphics: &GraphicsDevice,
        meshes: impl IntoIterator<Item = Option<&'a Mesh>>,
        materials: &[Material],
    ) -> Self {
        let mut vertices: Vec<GpuVertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut draws = Vec::new();
        for (position, mesh) in meshes.into_iter().enumerate() {
            let Some((mesh, material)) = mesh.and_then(|mesh| Some((mesh, materials.get(mesh.material)?)))
            else {
                continue;
            };
            let first_vertex = vertices.len() as u32;
            let first_index = indices.len() as u32;
            vertices.extend(mesh.vertices.iter().map(GpuVertex::from));
            indices.extend(&mesh.indices);
            draws.push(DrawCall {
                mesh: position,
                indices: first_index..indices.len() as u32,
                first_vertex,
                material: mesh.material,
                carrier: mesh.joint,
                pipeline: PipelineKey::new(material, mesh.culling),
                turn: material.turn,
            });
        }
        Self {
            vertices: store_buffer(
                graphics,
                "model vertices",
                bytemuck::cast_slice(&vertices),
                BufferUsages::VERTEX,
            ),
            indices: store_buffer(
                graphics,
                "model indices",
                bytemuck::cast_slice(&indices),
                BufferUsages::INDEX,
            ),
            materials: Vec::new(),
            pictures: Vec::new(),
            draws,
        }
    }
}

fn store_buffer(graphics: &GraphicsDevice, label: &str, contents: &[u8], usage: BufferUsages) -> Buffer {
    graphics.device.create_buffer_init(&BufferInitDescriptor {
        label: Some(label),
        contents,
        usage,
    })
}
