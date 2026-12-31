use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use super::OverlayColour;

/// A disc that always faces the camera.
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct OverlayPoint {
    /// Its place in the scene.
    pub place: Vec3,
    /// Its width, in pixels.
    pub size: f32,
    /// Its colour.
    pub colour: OverlayColour,
}
