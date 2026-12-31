use glam::{Vec2, Vec3};

use crate::view::ViewSpace;

/// What the mouse does during a gesture, and where it is seen from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GestureView {
    /// Where the places are on the screen.
    pub space: ViewSpace,
    /// The way the camera looks.
    pub forward: Vec3,
    /// Where the mouse is, in points.
    pub mouse: Vec2,
    /// Whether the gesture goes by whole steps.
    pub snaps: bool,
    /// Length of a step of a move.
    pub step: f32,
}
