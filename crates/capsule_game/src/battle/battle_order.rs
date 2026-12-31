use capsule_content::definition::battle::BattlePlan;
use capsule_content::definition::common::DefinitionId;

/// A battle to start, and how the player sees it.
#[derive(Debug, Clone)]
pub struct BattleOrder {
    /// Where the battle is, who fights and what ends it.
    pub plan: BattlePlan,
    /// Rules of the battle, unless the plan has its own.
    pub rules: DefinitionId,
    /// How the camera follows the player.
    pub camera: DefinitionId,
    /// How the machine plays.
    pub mind: DefinitionId,
    /// Whether the machine also plays the borgs of the player.
    pub is_watched: bool,
    /// What the luck of the battle comes from.
    pub seed: u64,
    /// Position of the controller of the only player this computer shows, or nothing when it shows everybody.
    pub own_port: Option<usize>,
}
