use glam::Vec3;

/// Where a battle is seen from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewer {
    /// Place of the camera.
    pub eye: Vec3,
    /// What is upwards for it.
    pub height: Vec3,
}
