use glam::Vec3;

use super::{BodyMotion, PieceAnimation};

/// What a piece does at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PieceMoment<'a> {
    /// The movement it plays, and the frame it has reached.
    pub animation: Option<(&'a PieceAnimation, f32)>,
    /// How it plays this movement.
    pub motion: BodyMotion,
    /// Place given to the piece, instead of its own.
    pub translation: Option<Vec3>,
    /// Angles around X, Y and Z in radians given to the piece, instead of its own.
    pub rotation: Option<Vec3>,
    /// Size given to the piece, instead of its own.
    pub scale: Option<Vec3>,
    /// What the size of the piece is multiplied by, even when its movement changes it.
    pub zoom: Option<f32>,
    /// Turn around its own X, Y and Z axes in radians, after all the others.
    pub spin: Vec3,
}
