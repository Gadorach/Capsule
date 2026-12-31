use bytemuck::{Pod, Zeroable};
use capsule_model::mesh::Vertex;
use wgpu::{BufferAddress, VertexAttribute, VertexBufferLayout, VertexStepMode, vertex_attr_array};

/// A vertex as the graphics card reads it.
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct GpuVertex {
    position: [f32; 3],
    normal: [f32; 3],
    coordinates: [f32; 2],
    colour: [f32; 4],
    joints: [u16; 4],
    weights: [f32; 4],
}

impl GpuVertex {
    const ATTRIBUTES: [VertexAttribute; 6] = vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x2,
        3 => Float32x4,
        4 => Uint16x4,
        5 => Float32x4,
    ];

    /// How the vertices are stored.
    pub(crate) const LAYOUT: VertexBufferLayout<'static> = VertexBufferLayout {
        array_stride: size_of::<Self>() as BufferAddress,
        step_mode: VertexStepMode::Vertex,
        attributes: &Self::ATTRIBUTES,
    };
}

impl From<&Vertex> for GpuVertex {
    fn from(vertex: &Vertex) -> Self {
        Self {
            position: vertex.position.into(),
            normal: vertex.normal.into(),
            coordinates: vertex.coordinates.into(),
            colour: vertex.colour.into(),
            joints: vertex.joints,
            weights: vertex.weights,
        }
    }
}
