use glam::{Mat3, Vec3};

use crate::battle::strike::StruckPart;
use crate::unit::{Struck, UnitId};

/// Where an effect appears, and what makes it.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::battle) struct EffectOrder {
    /// The unit that makes it, whose file and tempo it can have.
    pub(in crate::battle) maker: UnitId,
    /// Moment of the colours that the pieces of the effect do not have themselves.
    pub(in crate::battle) frame: f32,
    /// Where it appears.
    pub(in crate::battle) place: Vec3,
    /// Its axes.
    pub(in crate::battle) axes: Mat3,
    /// What it is multiplied by.
    pub(in crate::battle) size: f32,
    /// What it follows, if it does.
    pub(in crate::battle) anchor: Option<EffectAnchor>,
    /// The points of the body of the unit where a power shows, if some of its pieces are there.
    pub(in crate::battle) points: Vec<EffectPoint>,
}

/// A point of the body of a unit where a piece of an effect is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::battle) struct EffectPoint {
    /// Where it is.
    pub(in crate::battle) place: Vec3,
    /// What the size of the piece is multiplied by there.
    pub(in crate::battle) size: f32,
}

/// What an effect stays on.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::battle) enum EffectAnchor {
    /// Something that is struck.
    Struck(StruckAnchor),
    /// The unit that makes it.
    Maker,
}

/// Something that is struck, which an effect stays on.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::battle) struct StruckAnchor {
    /// What is struck.
    pub(in crate::battle) struck: Struck,
    /// Part of it that is struck.
    pub(in crate::battle) spot: StruckPart,
    /// Where it is struck.
    pub(in crate::battle) contact: Vec3,
}
