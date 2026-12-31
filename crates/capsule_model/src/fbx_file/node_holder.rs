use glam::Affine3A;

/// What a node hangs from.
#[derive(Debug, Clone, Copy)]
pub(super) struct NodeHolder {
    /// Its position, unless it is the top of the file.
    pub(super) position: Option<usize>,
    /// Where it is at rest from the world of the file.
    pub(super) rest: Affine3A,
}
