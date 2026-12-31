use capsule_model::skeleton::HeldPart;

/// A part of a body that only comes little by little where its joint holds it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LatePart {
    /// The part.
    pub held: HeldPart,
    /// Share of the place it had at the last tick that it keeps.
    pub share: f32,
}
