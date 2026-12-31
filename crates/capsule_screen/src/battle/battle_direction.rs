use super::BattleShot;

/// How a battle goes on under a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleDirection {
    /// Whether it goes on.
    pub runs: bool,
    /// Whether its units play and its time passes, once it goes on.
    pub is_played: bool,
    /// Whether its units are heard.
    pub is_heard: bool,
    /// What its cameras show.
    pub shot: BattleShot,
    /// Whether the players leave what its cameras show instead of them, when they can.
    pub leaves_path: bool,
    /// Whether what the players already hold as it goes on does nothing until they press it again.
    pub forgets_presses: bool,
}

impl Default for BattleDirection {
    /// A battle that is fought.
    fn default() -> Self {
        Self {
            runs: true,
            is_played: true,
            is_heard: true,
            shot: BattleShot::default(),
            leaves_path: false,
            forgets_presses: false,
        }
    }
}
