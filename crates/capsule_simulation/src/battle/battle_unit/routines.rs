use super::BattleUnit;
use crate::battle::{BattleError, BattleRules};
use crate::unit::UnitHums;

/// What a borg does besides its actions.
impl BattleUnit {
    /// Starts what its borg does besides its actions.
    pub(super) fn take_routines(&mut self, rules: &BattleRules) -> Result<(), BattleError> {
        let routines = self.spawn.profile.borg.routines.iter();
        self.routines = routines
            .filter_map(|id| rules.routines.get(id).cloned())
            .collect();
        for routine in &self.routines {
            routine.start.apply(&rules.engine, &mut self.scope)?;
        }
        Ok(())
    }

    /// Does what its borg does besides its actions, which sees what its upper body does.
    pub(super) fn follow_routines(&mut self, rules: &BattleRules) -> Result<(), BattleError> {
        for routine in self.routines.clone() {
            self.with_upper(|scope| routine.tick.apply(&rules.engine, scope))?;
        }
        Ok(())
    }

    /// Holds the sounds its borg makes by itself.
    pub(super) fn hum(&mut self, rules: &BattleRules) {
        let state = self.scope.unit();
        let borg = &self.spawn.profile.borg;
        let hums = UnitHums {
            rules: &rules.definition.sounds,
            hums: &borg.sounds.hums,
            size: state.size,
            role: &state.body.role,
            sequence: &state.acting_layer().sequence,
            previous_pose: &self.previous_pose,
            pose: &self.pose,
        };
        let sounds = hums.heard();
        self.scope.unit_mut().sounds.extend(sounds);
    }
}
