/// What a tick does to a battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BattlePace {
    /// Nothing at all happens.
    Stopped,
    /// The plan and the time go on, but nothing moves.
    Still,
    /// Everything goes on.
    Running,
}
