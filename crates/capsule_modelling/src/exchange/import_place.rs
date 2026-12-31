/// Where the surfaces go when none of their joints has the name of one of the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportPlace {
    /// The part they go to.
    pub part: usize,
    /// The joint that carries them, by its position in the part.
    pub joint: usize,
}
