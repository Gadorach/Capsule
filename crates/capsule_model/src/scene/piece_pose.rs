use glam::Affine3A;

/// A piece at one moment.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PiecePose {
    /// Transform of each joint in the scene.
    pub joints: Vec<Affine3A>,
    /// Whether each joint shows its surfaces.
    pub visible: Vec<bool>,
}
