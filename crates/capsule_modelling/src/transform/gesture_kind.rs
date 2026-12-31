/// What a gesture does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GestureKind {
    /// It moves.
    #[default]
    Move,
    /// It turns.
    Turn,
    /// It makes larger or smaller.
    Scale,
}
