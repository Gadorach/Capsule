use glam::Vec3;

/// Where a camera is, and what it looks at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPlace {
    /// Its place.
    pub eye: Vec3,
    /// What it looks at.
    pub focus: Vec3,
    /// Vertical field of view, in degrees.
    pub field_of_view: f32,
    /// Height of what is seen at the focus.
    pub height: f32,
    /// Nearest and farthest distances drawn.
    pub depths: [f32; 2],
}
