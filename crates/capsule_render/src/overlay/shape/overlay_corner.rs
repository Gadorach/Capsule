use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use super::OverlayColour;

/// A corner of a triangle.
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct OverlayCorner {
    /// Its place in the scene.
    pub place: Vec3,
    /// Its colour.
    pub colour: OverlayColour,
}
