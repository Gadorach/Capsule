use capsule_model::scene::Framing;
use glam::Mat4;
use wgpu::{BindGroup, BindGroupDescriptor, BindGroupEntry};

use super::camera_uniform::CameraUniform;
use super::instance_uniform::InstanceUniform;
use super::lighting_uniform::LightingUniform;
use crate::device::GraphicsDevice;
use crate::memory::{DataPart, DrawingData, SentData};
use crate::pipeline::{BindingLayouts, CAMERA_BINDING, INSTANCES_BINDING, JOINTS_BINDING, LIGHTING_BINDING};
use crate::scene::Scene;

/// How a scene is shown.
#[derive(Debug, Clone, Copy)]
pub(super) struct SceneView {
    /// How the part that is drawn on shows it.
    pub(super) framing: Framing,
    /// Whether the edges of the textures that have holes are drawn again, finer than their pixels.
    pub(super) redraws_edges: bool,
}

/// Where what every instance of a scene reads is in the data of the drawing.
#[derive(Debug, Clone, Copy)]
pub(super) struct FrameParts {
    camera: DataPart,
    lighting: DataPart,
    joints: DataPart,
    instances: DataPart,
}

impl FrameParts {
    /// Adds the camera, the lights and the joints of a scene to the data of the drawing.
    pub(super) fn gather(data: &mut DrawingData, scene: &Scene, view: &SceneView) -> Self {
        let mut joints: Vec<Mat4> = Vec::new();
        let mut instances: Vec<InstanceUniform> = Vec::with_capacity(scene.instances.len());
        for instance in &scene.instances {
            instances.push(InstanceUniform::new(instance, joints.len(), view.framing.spread));
            joints.extend(instance.joints.iter().map(|joint| Mat4::from(joint.skin)));
        }
        // A binding cannot be empty.
        if joints.is_empty() {
            joints.push(Mat4::IDENTITY);
        }
        if instances.is_empty() {
            instances.push(InstanceUniform::default());
        }
        let camera = CameraUniform::new(&scene.camera, scene.fog.as_ref(), view);
        Self {
            camera: data.add(&[camera]),
            lighting: data.add(&[LightingUniform::from(&scene.lighting)]),
            joints: data.add(&joints),
            instances: data.add(&instances),
        }
    }

    /// Binds them once they are in the graphics card.
    pub(super) fn bind(
        &self,
        graphics: &GraphicsDevice,
        layouts: &BindingLayouts,
        sent: &SentData,
    ) -> BindGroup {
        let parts = [
            (CAMERA_BINDING, self.camera),
            (LIGHTING_BINDING, self.lighting),
            (JOINTS_BINDING, self.joints),
            (INSTANCES_BINDING, self.instances),
        ];
        let entries = parts.map(|(binding, part)| BindGroupEntry {
            binding,
            resource: sent.binding(part),
        });
        graphics.device.create_bind_group(&BindGroupDescriptor {
            label: Some("frame"),
            layout: &layouts.frame,
            entries: &entries,
        })
    }
}
