use glam::Vec3;

/// Where a straight line goes through the stage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossing {
    /// What it goes through.
    pub surface: Surface,
    /// The place.
    pub place: Vec3,
    /// Direction it faces there, of length 1.
    pub normal: Vec3,
}

/// A part of the stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// What units stand on.
    Floor,
    /// What bodies cannot go through.
    Wall,
    /// What limits how high units go.
    Ceiling,
}
