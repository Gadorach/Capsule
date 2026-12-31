use std::collections::BTreeMap;
use std::fmt::{self, Formatter};
use std::sync::Arc;

use capsule_content::definition::battle::{BattlePlan, Engagement, Refusal};
use capsule_content::definition::common::DefinitionId;

use super::{UnitOrders, UnitSpawn};
use crate::angle::Heading;
use crate::battle::BattleError;
use crate::unit::UnitProfile;
use glam::Vec3;

/// The plan of a battle, with everything it needs.
///
/// It never changes, and only its name is written.
#[derive(Clone)]
pub struct Forces {
    /// The plan, its groups being already drawn.
    pub plan: BattlePlan,
    /// How the machine plays.
    pub mind: DefinitionId,
    /// What the luck of the battle comes from.
    pub seed: u64,
}

/// A borg of a plan, before it has a place.
#[derive(Debug, Clone, Copy)]
pub(super) struct BorgOrder<'a> {
    /// The borg.
    pub(super) borg: &'a DefinitionId,
    /// Its colour, or nothing for the usual one.
    pub(super) colour: Option<&'a String>,
    /// Its level.
    pub(super) level: i32,
    /// Its team.
    pub(super) team: usize,
    /// Whether a player leads it.
    pub(super) is_player: bool,
    /// Whether the machine plays it while that player is not there.
    pub(super) has_stand_in: bool,
    /// How well the machine plays it.
    pub(super) skill: u32,
    /// What it tries to do.
    pub(super) engagement: Engagement,
    /// What it never does.
    pub(super) refusals: &'a [Refusal],
    /// Who leads it.
    pub(super) commander: Option<&'a DefinitionId>,
    /// Manner of speaking of the one who leads it.
    pub(super) manner: u32,
}

impl fmt::Debug for Forces {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Forces").finish_non_exhaustive()
    }
}

impl Forces {
    /// A borg of the plan, among `profiles`, ready to be placed.
    pub(super) fn spawn(
        &self,
        profiles: &BTreeMap<DefinitionId, Arc<UnitProfile>>,
        order: &BorgOrder,
    ) -> Result<UnitSpawn, BattleError> {
        let profile = profiles
            .get(order.borg)
            .ok_or_else(|| BattleError::UnloadedBorg {
                borg: order.borg.clone(),
            })?;
        let team = self.plan.teams.get(order.team);
        Ok(UnitSpawn {
            colour: order.colour.unwrap_or(&profile.borg.default_colour).clone(),
            profile: Arc::clone(profile),
            level: order.level,
            team: order.team,
            mind: (!order.is_player).then(|| self.mind.clone()),
            stand_in: (order.is_player && order.has_stand_in).then(|| self.mind.clone()),
            orders: UnitOrders {
                skill: order.skill,
                engagement: order.engagement,
                refusals: order.refusals.to_vec(),
                seeks_players: team.is_some_and(|team| team.seeks_players),
                besieges: team.is_some_and(|team| team.besieges),
            },
            commander: order.commander.cloned(),
            manner: order.manner as usize,
            is_first: true,
            is_free: false,
            position: Vec3::ZERO,
            facing: Heading::default(),
            arrival: None,
        })
    }
}
