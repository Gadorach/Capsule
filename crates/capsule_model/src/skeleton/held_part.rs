/// One of the parts that a body holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldPart {
    /// Part of the model.
    pub part: usize,
    /// How many times the body holds the part before this one.
    pub copy: usize,
}

impl HeldPart {
    /// The body itself.
    pub const BODY: Self = Self { part: 0, copy: 0 };
}
