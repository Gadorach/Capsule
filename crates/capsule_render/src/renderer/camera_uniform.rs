use bytemuck::{Pod, Zeroable};
use capsule_model::light::Fog;
use glam::Mat4;

use super::frame_bindings::SceneView;
use crate::scene::CameraView;

/// A camera and the haze it sees, as the graphics card reads them.
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct CameraUniform {
    view_projection: Mat4,
    view: Mat4,
    position: [f32; 4],
    fog_colour: [f32; 4],
    /// Distance where the haze begins, and how much it thickens with each unit of distance.
    fog_range: [f32; 4],
    /// Whether the edges of the textures that have holes are drawn again, finer than their pixels, then nothing.
    redraws_edges: [u32; 4],
}

impl CameraUniform {
    /// The camera for a part of a picture.
    pub(super) fn new(camera: &CameraView, fog: Option<&Fog>, view: &SceneView) -> Self {
        let place = camera.view();
        let (fog_colour, fog_range) = fog.map_or(([0.0; 4], [0.0; 4]), |fog| {
            let thickening = (fog.far - fog.near).max(f32::EPSILON).recip();
            (fog.colour.extend(1.0).into(), [fog.near, thickening, 0.0, 0.0])
        });
        Self {
            view_projection: camera.lens.projection(view.framing) * place,
            view: place,
            position: camera.eye.extend(1.0).into(),
            fog_colour,
            fog_range,
            redraws_edges: [view.redraws_edges.into(), 0, 0, 0],
        }
    }
}
