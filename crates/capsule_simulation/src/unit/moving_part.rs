use capsule_model::skeleton::HeldPart;

/// A part of a body that plays the movement its model keeps for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovingPart {
    /// The part.
    pub held: HeldPart,
    /// Frame its movement is taken to, nothing when it goes on from the one it has reached.
    pub frame: Option<f32>,
    /// Frames its movement goes on by in the tick.
    pub pace: f32,
}

impl MovingPart {
    /// The body itself, which stays at a frame of its movement.
    pub(super) const fn body(frame: f32) -> Self {
        Self {
            held: HeldPart::BODY,
            frame: Some(frame),
            pace: 0.0,
        }
    }
}
