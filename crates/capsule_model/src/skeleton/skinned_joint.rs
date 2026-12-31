use glam::{Affine3A, Vec3};

/// A joint in a pose, and what it does to the vertices it moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkinnedJoint {
    /// Its place in the world.
    ///
    /// Two joints at the same place give the same one, which `skin` cannot tell as it is rounded.
    pub place: Vec3,
    /// Transform of its vertices from the model at rest to the world.
    pub skin: Affine3A,
}

impl From<Affine3A> for SkinnedJoint {
    /// A joint that was at the origin at rest.
    fn from(joint: Affine3A) -> Self {
        Self {
            place: joint.translation.into(),
            skin: joint,
        }
    }
}
