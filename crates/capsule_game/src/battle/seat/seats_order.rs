use std::collections::BTreeMap;

use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{CameraDefinition, CameraPath, CameraShots};

use super::SeatOrder;

/// How the views of a battle are made.
#[derive(Debug, Clone)]
pub struct SeatsOrder<'a> {
    /// How the cameras move.
    pub definition: CameraDefinition,
    /// Ways they show for a moment what a unit does.
    pub shots: BTreeMap<DefinitionId, CameraShots>,
    /// Who has each borg, in the order of the battle.
    pub orders: Vec<SeatOrder>,
    /// How the borgs of the players that become giants are shown first.
    pub opening: Option<&'a CameraPath>,
    /// Position of the controller of the only player this computer shows, or nothing when it shows everybody.
    pub own_port: Option<usize>,
}
