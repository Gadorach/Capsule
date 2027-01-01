use std::sync::Arc;

use glam::Vec3;

use super::{BattleUnit, CastAction};
use crate::action::CompiledAction;
use crate::angle::Heading;
use crate::arena::Arena;
use crate::battle::{BattleError, BattleRules, UnitSpawn};
use crate::unit::UnitProfile;

/// What decides the luck of a unit that nobody fights with.
const SHOWN_SEED: u64 = 0;

/// How a unit is only looked at.
impl BattleUnit {
    /// Puts a unit on the floor of an arena, where it only plays the clip or the sequence of a name.
    pub(in crate::battle) fn shown(
        rules: &BattleRules,
        arena: &Arena,
        spawn: UnitSpawn,
        movement: &str,
    ) -> Result<Self, BattleError> {
        let cast = showing(&spawn.profile, movement);
        let mut unit = Self::acting(rules, spawn, SHOWN_SEED, cast, None)?;
        unit.scope.unit_mut().grounded = true;
        unit.end_start(rules, arena)?;
        Ok(unit)
    }

    /// Goes on with another clip or another sequence, whose first frame it shows.
    pub(in crate::battle) fn show(
        &mut self,
        rules: &BattleRules,
        arena: &Arena,
        movement: &str,
    ) -> Result<(), BattleError> {
        let cast = showing(&self.spawn.profile, movement);
        self.enter(rules, cast)?;
        self.end_start(rules, arena)
    }

    /// Ends the tick in which it has started what it plays, which goes on in the next one.
    fn end_start(&mut self, rules: &BattleRules, arena: &Arena) -> Result<(), BattleError> {
        let layers = self.scope.unit_mut().layers_mut();
        layers.for_each(|layer| layer.ticks += 1);
        self.finish_tick(rules, arena)?;
        Ok(())
    }

    /// Puts the unit somewhere and turns it, as if it had gone there by itself.
    pub(in crate::battle) fn stand(&mut self, position: Vec3, facing: Heading) {
        let state = self.scope.unit_mut();
        state.position = position;
        state.facing = facing;
        state.heading = facing;
    }
}

/// Playing a movement, in the role of this name if the borg has it: what is only a part of an attack has none.
fn showing(profile: &UnitProfile, movement: &str) -> CastAction {
    let has_role = profile.borg.actions.contains_key(movement);
    CastAction {
        form: None,
        role: if has_role { movement } else { "" }.into(),
        action: Arc::new(CompiledAction::show(movement)),
    }
}
