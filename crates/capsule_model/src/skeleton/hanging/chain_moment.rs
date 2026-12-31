use glam::Vec3;

/// What a model does in a tick, for the chains that hang from it.
#[derive(Clone, Copy)]
pub struct ChainMoment<'a> {
    /// Size of the model.
    pub size: f32,
    /// How far the model has gone since the last tick.
    pub movement: Vec3,
    /// Whether the model is in the air.
    pub is_airborne: bool,
    /// Whether the chains keep the shape they have.
    pub is_held: bool,
    /// Height of the ground under a place.
    pub ground: &'a dyn Fn(Vec3) -> f32,
}

impl ChainMoment<'_> {
    /// Whether the model rises in the air.
    pub(super) fn rises(&self) -> bool {
        self.is_airborne && self.movement.y > 0.0
    }
}
