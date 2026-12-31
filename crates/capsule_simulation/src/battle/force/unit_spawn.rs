use std::sync::Arc;

use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{ArrivalDefinition, ForceDefinition};
use glam::Vec3;

use super::{FurtherLevels, UnitOrders};
use crate::angle::Heading;
use crate::battle::BattleError;
use crate::unit::UnitProfile;

/// A unit to add to a battle.
#[derive(Debug, Clone)]
pub struct UnitSpawn {
    /// Its borg.
    pub profile: Arc<UnitProfile>,
    /// Its colour.
    pub colour: String,
    /// Its level, from 0.
    pub level: i32,
    /// Its team.
    pub team: usize,
    /// How the machine plays it, or nothing when it follows the commands of the battle.
    pub mind: Option<DefinitionId>,
    /// How the machine plays it while the player it belongs to is not there, or nothing when nobody does.
    pub stand_in: Option<DefinitionId>,
    /// How the machine must play it.
    pub orders: UnitOrders,
    /// Who leads it, if anyone does.
    pub commander: Option<DefinitionId>,
    /// Manner of speaking of the one who leads it.
    pub manner: usize,
    /// Whether it is the first borg of the one who leads it.
    pub is_first: bool,
    /// Whether its team loses no energy with it.
    pub is_free: bool,
    /// Where its feet are.
    pub position: Vec3,
    /// Direction it looks at.
    pub facing: Heading,
    /// How it appears, or nothing when it is there at once.
    pub arrival: Option<ArrivalDefinition>,
}

impl UnitSpawn {
    /// Hit points it starts with, `levels` telling those of the levels its borg does not have.
    pub(in crate::battle) fn health(&self, levels: &FurtherLevels) -> Result<f32, BattleError> {
        levels.health(self).ok_or_else(|| BattleError::MissingHealth {
            borg: self.profile.id.clone(),
            colour: self.colour.clone(),
        })
    }

    /// Energy its team loses with it.
    #[must_use]
    pub fn cost(&self, force: &ForceDefinition) -> f32 {
        if self.is_free {
            return 0.0;
        }
        let cost = self.profile.borg.energy_cost.get(&self.colour);
        let cost = cost.copied().unwrap_or_default() as f32;
        if self.mind.is_some() {
            (cost * force.machine_cost).floor()
        } else {
            cost
        }
    }
}
