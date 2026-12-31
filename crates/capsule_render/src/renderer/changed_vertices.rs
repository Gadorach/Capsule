use std::collections::HashMap;

use crate::memory::{DataPart, DrawingData};
use crate::model::GpuVertex;
use crate::scene::Scene;

/// Vertices that replace those of the models in some instances of a scene.
#[derive(Debug)]
pub(super) struct ChangedVertices {
    pub(super) part: DataPart,
    /// Position of the first vertex of each mesh, by position of the instance and of the mesh.
    first_vertices: HashMap<(usize, usize), u32>,
}

impl ChangedVertices {
    /// Adds the vertices to the data of the drawing, or nothing when the scene changes none.
    pub(super) fn gather(data: &mut DrawingData, scene: &Scene) -> Option<Self> {
        let mut vertices: Vec<GpuVertex> = Vec::new();
        let mut first_vertices = HashMap::new();
        for (index, instance) in scene.instances.iter().enumerate() {
            for (mesh, changed) in &instance.vertices {
                first_vertices.insert((index, *mesh), vertices.len() as u32);
                vertices.extend(changed.iter().map(GpuVertex::from));
            }
        }
        if vertices.is_empty() {
            return None;
        }
        Some(Self {
            part: data.add(&vertices),
            first_vertices,
        })
    }

    /// Position of the first vertex of a mesh in an instance, when it is changed there.
    pub(super) fn first_vertex(&self, instance: usize, mesh: usize) -> Option<u32> {
        self.first_vertices.get(&(instance, mesh)).copied()
    }
}
