/// A battle, as far as a rehearsal needs it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BattleGlance {
    /// Whether the units fight, so that the battle can be cut short.
    pub is_running: bool,
    /// Whether the player has won, once the battle has ended by itself.
    pub outcome: Option<bool>,
    /// Borgs of the other side.
    pub opponents: Vec<SeenBorg>,
    /// Hit points of the borgs that are there, on both sides.
    pub health: f32,
}

/// A borg of a battle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenBorg {
    /// Its identifier.
    pub borg: String,
    /// Its colour.
    pub colour: String,
}
