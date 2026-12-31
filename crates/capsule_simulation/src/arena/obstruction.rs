use super::Crossing;

/// What stops something that goes straight on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Obstruction {
    /// The stage, where the way goes through it.
    Stage(Crossing),
    /// The limits of the stage.
    Limits,
}
