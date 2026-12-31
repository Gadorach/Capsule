/// How a battle has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleRecord {
    /// Whether the player has won, or what the campaign was told of a battle that is cut short.
    pub is_won: bool,
    /// Whether the battle was cut short, so that nobody has won it.
    pub is_cut: bool,
    /// Ticks it has lasted.
    pub ticks: u32,
    /// Ticks since a borg was hurt, which tells a battle that goes nowhere from a long one.
    pub quiet_ticks: u32,
}
