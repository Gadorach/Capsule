use glam::{Affine3A, Vec3};
use rhai::ImmutableString;

/// Something that a projectile does and that is seen where it happens.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::battle) enum ProjectileSight {
    /// It leaves, `Affine3A` being its transform to the world then.
    Leaving(Affine3A),
    /// It meets the stage.
    Wall {
        /// Where it does.
        place: Vec3,
        /// Direction the stage faces there, of length 1.
        normal: Vec3,
    },
    /// Its behaviour shows something.
    Shown {
        /// Name of the effect.
        effect: ImmutableString,
        /// Its transform to the world then.
        placement: Affine3A,
    },
}
