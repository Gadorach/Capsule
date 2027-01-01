use rhai::ImmutableString;

use super::BattleUnit;
use crate::battle::{BattleError, BattleRules};
use crate::unit::{ConditionOrder, ConditionState};

impl BattleUnit {
    /// Lets a tick of the battle pass, however slow the unit is.
    pub(super) fn pass_battle_time(&mut self, rules: &BattleRules) -> Result<(), BattleError> {
        rules
            .time
            .apply(&rules.engine, &mut self.scope, &self.spawn.profile.borg)?;
        self.follow_conditions(rules)?;
        for name in self.condition_names() {
            let Some(condition) = rules.conditions.get(name.as_str()) else {
                continue;
            };
            if condition.passes.is_true(&rules.engine, &mut self.scope)?
                && !self.scope.unit_mut().pass_condition(&name)
            {
                self.end_condition(rules, &name)?;
            } else {
                condition.tick.apply(&rules.engine, &mut self.scope)?;
            }
        }
        Ok(())
    }

    /// Receives and loses the conditions that the scripts have asked for.
    pub(super) fn follow_conditions(&mut self, rules: &BattleRules) -> Result<(), BattleError> {
        for name in std::mem::take(&mut self.scope.unit_mut().cured) {
            self.end_condition(rules, &name)?;
        }
        for ConditionOrder { name, level } in std::mem::take(&mut self.scope.unit_mut().suffered) {
            let condition = rules.conditions.get(name.as_str());
            let condition = condition.ok_or_else(|| BattleError::UnknownCondition {
                name: name.to_string(),
            })?;
            if !condition.when.is_true(&rules.engine, &mut self.scope)? {
                continue;
            }
            let conditions = &mut self.scope.unit_mut().conditions;
            let current = conditions.get(&name).copied();
            let level = current.map_or(level, |current| condition.stacking.combine(current.level, level));
            let ticks = match (current, condition.renewed_ticks) {
                (Some(current), Some(least)) => current.ticks.max(least),
                _ => condition.ticks,
            };
            conditions.insert(name, ConditionState { level, ticks });
            if current.is_none() {
                condition.start.apply(&rules.engine, &mut self.scope)?;
            }
        }
        Ok(())
    }

    /// Ends the conditions that do not go on when the unit turns into another borg.
    pub(super) fn shed_conditions(&mut self, rules: &BattleRules) -> Result<(), BattleError> {
        for name in self.condition_names() {
            let condition = rules.conditions.get(name.as_str());
            if condition.is_none_or(|condition| !condition.outlives_forms) {
                self.end_condition(rules, &name)?;
            }
        }
        Ok(())
    }

    fn end_condition(&mut self, rules: &BattleRules, name: &ImmutableString) -> Result<(), BattleError> {
        if self.scope.unit_mut().conditions.remove(name).is_some()
            && let Some(condition) = rules.conditions.get(name.as_str())
        {
            condition.end.apply(&rules.engine, &mut self.scope)?;
        }
        Ok(())
    }

    fn condition_names(&self) -> Vec<ImmutableString> {
        self.state().conditions.keys().cloned().collect()
    }
}
