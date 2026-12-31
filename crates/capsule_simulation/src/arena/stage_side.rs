use glam::Vec3;

/// A side of the stage, seen from a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageSide {
    /// The way across it to the inside of the stage.
    pub inwards: Vec3,
    /// How far the place is from it.
    pub distance: f32,
}
