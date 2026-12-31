use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use super::OverlayColour;

/// A straight line between two places.
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct OverlayLine {
    /// Its ends in the scene.
    pub ends: [Vec3; 2],
    /// The colour of each of its ends.
    pub colours: [OverlayColour; 2],
    /// Its width, in pixels.
    pub width: f32,
}

impl OverlayLine {
    /// A line of a single colour.
    #[must_use]
    pub const fn plain(ends: [Vec3; 2], colour: OverlayColour, width: f32) -> Self {
        Self {
            ends,
            colours: [colour; 2],
            width,
        }
    }
}
