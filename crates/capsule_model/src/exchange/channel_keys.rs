use glam::{Vec3, Vec4};

use super::KeyCurve;

/// The keys of what changes on a node.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ChannelKeys {
    /// Position relative to the parent.
    Translation(KeyCurve<Vec3>),
    /// Turn relative to the parent, as the numbers of a quaternion.
    Rotation(KeyCurve<Vec4>),
    /// Size relative to the parent.
    Scale(KeyCurve<Vec3>),
}
