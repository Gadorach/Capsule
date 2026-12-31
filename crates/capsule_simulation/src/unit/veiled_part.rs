use capsule_model::skeleton::HeldPart;

/// A part of a body that is seen through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VeiledPart {
    /// The part.
    pub held: HeldPart,
    /// How little it is seen through, 1 being not at all.
    pub opacity: f32,
}
