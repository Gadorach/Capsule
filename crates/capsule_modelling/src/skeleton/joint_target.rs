use glam::Affine3A;

use super::JointPlace;

/// Where a joint has to be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum JointTarget {
    /// Somewhere in the part.
    InPart(Affine3A),
    /// Somewhere from its parent.
    FromParent(JointPlace),
}
