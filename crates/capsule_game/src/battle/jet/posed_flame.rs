use capsule_content::asset::PictureReference;
use glam::{Affine3A, Vec3};

/// A flame of a jet that is lit, placed in the world.
#[derive(Debug, Clone, PartialEq)]
pub struct PosedFlame {
    /// Position of its jet in the borg, then its own in the jet.
    pub place: (usize, usize),
    /// What shows it.
    pub picture: PictureReference,
    /// Direction away from its end, whose length is 1.
    pub direction: Vec3,
    /// Its place, its size and its direction.
    pub placement: Affine3A,
}

impl PosedFlame {
    /// The flame between this moment and the next one, `share` going from 0 to 1.
    pub fn towards(&self, next: &Self, share: f32) -> Self {
        let (from, to) = (self.placement, next.placement);
        let matrix = from.matrix3 + (to.matrix3 - from.matrix3) * share;
        Self {
            placement: Affine3A {
                matrix3: matrix,
                translation: from.translation.lerp(to.translation, share),
            },
            ..next.clone()
        }
    }
}
