use capsule_simulation::contact::ConvexVolume;

/// A piece of the stage that can hide a unit from its camera.
#[derive(Debug, Clone, PartialEq)]
pub struct SolidPiece {
    /// Position of the piece in the scene of the stage.
    pub piece: usize,
    /// What it fills.
    pub volumes: Vec<ConvexVolume>,
}
