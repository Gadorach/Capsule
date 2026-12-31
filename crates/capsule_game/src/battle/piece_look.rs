use glam::{Affine3A, Vec3};

use super::piece_veil::PieceVeil;

/// How a piece of a scene is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PieceLook {
    /// Moment of its colours, in frames.
    pub frame: f32,
    /// Moment of its shape, in frames, when it is not the one of its colours.
    pub shape: Option<f32>,
    /// Whether these moments start again once its animation is over.
    pub repeats: bool,
    /// Share of it that is seen, 1 keeping its own opacity.
    pub opacity: f32,
    /// Colour added to its own.
    pub glow: Vec3,
    /// Its transform to the world.
    pub placement: Affine3A,
    /// Whether the fog reaches it.
    pub is_in_fog: bool,
    /// How much of it hides what is behind it.
    pub veil: PieceVeil,
}

impl PieceLook {
    /// A piece as it is in its scene, placed somewhere.
    pub const fn at(placement: Affine3A) -> Self {
        Self {
            frame: 0.0,
            shape: None,
            repeats: false,
            opacity: 1.0,
            glow: Vec3::ZERO,
            placement,
            is_in_fog: true,
            veil: PieceVeil::Nothing,
        }
    }
}
