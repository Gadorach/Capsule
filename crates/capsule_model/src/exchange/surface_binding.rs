use glam::Affine3A;

/// What moves the corners of a surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SurfaceBinding {
    /// The node.
    pub(crate) node: usize,
    /// Way from the space of the surface to the one of the node.
    pub(crate) placement: Affine3A,
}
