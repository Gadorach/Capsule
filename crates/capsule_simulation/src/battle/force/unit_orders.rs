use capsule_content::definition::battle::{Engagement, Refusal};
use serde::Serialize;

/// How the machine must play a unit.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct UnitOrders {
    /// How well, from 0 to 15.
    pub skill: u32,
    /// What the unit tries to do.
    pub engagement: Engagement,
    /// What the unit never does.
    pub refusals: Vec<Refusal>,
    /// Whether it sometimes chooses a player instead of the nearest enemy.
    pub seeks_players: bool,
    /// Whether it goes for what an enemy hides behind, when the borg of that one says how.
    pub besieges: bool,
}
