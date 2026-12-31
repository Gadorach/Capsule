use super::Dye;

/// What a model file can hold, whose colours can change into others.
pub trait Dyeable {
    /// Changes all its colours, each of them taking the first dye that is for it.
    fn dye(&mut self, dyes: &[Dye]);
}
