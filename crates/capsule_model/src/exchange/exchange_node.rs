use glam::{Quat, Vec3};

/// One place of a file, that others hang from.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ExchangeNode {
    /// Its name, if it has any.
    pub(crate) name: Option<String>,
    /// Node this one follows, which comes before it.
    pub(crate) parent: Option<usize>,
    /// Position relative to the parent.
    pub(crate) translation: Vec3,
    /// Turn relative to the parent.
    pub(crate) rotation: Quat,
    /// Size relative to the parent.
    pub(crate) scale: Vec3,
    /// Whether it only holds a light, a camera, or a surface that other nodes move.
    pub(crate) is_holder: bool,
}
