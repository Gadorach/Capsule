use glam::Affine3A;

/// A piece of an effect at some moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectSight {
    /// Position of the piece in the scene of the effect.
    pub piece: usize,
    /// Moment of its colours, in frames.
    pub frame: f32,
    /// Share of it that is seen.
    pub opacity: f32,
    /// Its transform to the world.
    pub placement: Affine3A,
}
