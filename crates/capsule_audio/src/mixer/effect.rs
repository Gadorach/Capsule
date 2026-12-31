use std::time::Duration;

use super::PendingSound;

/// A short sound to play.
#[derive(Debug)]
pub struct Effect {
    /// Which sound it is, so that it can be ended.
    pub sound: usize,
    /// Where it comes from.
    pub origin: EffectOrigin,
    /// Sounds that start together.
    pub layers: Vec<EffectLayer>,
}

/// Where a short sound comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectOrigin {
    /// Who makes it: each one has channels of its own.
    pub owner: usize,
    /// How loud it is, from 0 to 1.
    pub volume: f32,
    /// Its place from the left, -1, to the right, 1.
    pub pan: f32,
}

impl Default for EffectOrigin {
    fn default() -> Self {
        Self {
            owner: 0,
            volume: 1.0,
            pan: 0.0,
        }
    }
}

/// One of the sounds a short sound is made of.
#[derive(Debug)]
pub struct EffectLayer {
    /// The sound.
    pub sound: PendingSound,
    /// How loud it is, from 0 to 1.
    pub volume: f32,
    /// Its place from the left, -1, to the right, 1.
    pub pan: f32,
    /// How long it takes to fade once it is ended.
    pub release: Duration,
    /// Its channel, or nothing when no other sound changes it.
    pub channel: Option<usize>,
    /// Whether it ends the other sounds of its channel.
    pub is_exclusive: bool,
    /// Sounds of the same channel with a higher number keep an exclusive one from starting.
    pub priority: u8,
}
