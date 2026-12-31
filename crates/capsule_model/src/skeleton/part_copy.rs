use glam::Affine3A;

use super::HeldPart;

/// A part that the body already holds elsewhere, as another of its joints holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct PartCopy {
    /// Part of the model.
    pub part: usize,
    /// How many times the body holds the part before this one.
    pub copy: usize,
    /// Position in the model of the first joint of the part.
    pub first_joint: usize,
    /// Transform of each joint of the part.
    pub joints: Vec<Affine3A>,
}

impl PartCopy {
    /// The part it is.
    #[must_use]
    pub fn held(&self) -> HeldPart {
        HeldPart {
            part: self.part,
            copy: self.copy,
        }
    }
}
