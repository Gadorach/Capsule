use capsule_modelling::movement::KeyProperty;

/// Keys of the first movement of a part of a model.
///
/// They are those that give a joint or a material the same thing as this one has at the first frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeldKeys {
    /// The part.
    pub part: usize,
    /// What they change.
    pub property: KeyProperty,
    /// The first and the last frame at which they are, the model being shown at the last one.
    pub frames: [f32; 2],
}
