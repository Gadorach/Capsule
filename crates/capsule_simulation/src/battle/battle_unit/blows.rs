use std::sync::Arc;

use super::BattleUnit;
use crate::battle::{BattleError, BattleRules};
use crate::script::AssignmentList;
use crate::unit::{ActiveSwing, FallenUnit, HitReport};

/// What the hits do to a unit, and what those it gives bring it.
impl BattleUnit {
    fn apply_hit(
        &mut self,
        rules: &BattleRules,
        updates: &AssignmentList,
    ) -> Result<(), crate::script::ScriptError> {
        updates.apply_hit(
            &rules.engine,
            &mut self.scope,
            &self.spawn.profile.borg,
            &rules.definition,
        )
    }

    /// Lets its swings strike anew when it is time to.
    pub(in crate::battle) fn go_on_striking(&mut self) {
        let borg = Arc::clone(self.profile());
        for swing in self.swings_mut() {
            let parts = borg.swing(&swing.name);
            swing.go_on(parts, &borg.borg.strikes);
        }
    }

    /// Ranks its new swings among all those of the battle, `next` being the next rank.
    pub(in crate::battle) fn rank_swings(&mut self, next: &mut u64) {
        for swing in self.swings_mut() {
            swing.take_rank(next);
        }
    }

    /// Lets the time of the swings pass, once their hits have been found.
    pub(in crate::battle) fn advance_swings(&mut self) {
        let state = self.scope.unit_mut();
        if state.freeze_ticks > 0 {
            return;
        }
        for swing in state.layers_mut().filter_map(|layer| layer.swing.as_mut()) {
            swing.forget();
        }
        state.has_just_touched_afar = std::mem::take(&mut state.touches_afar);
    }

    /// Remembers that something it has shot has hit something for it.
    pub(in crate::battle) fn touch_afar(&mut self) {
        self.scope.unit_mut().touches_afar = true;
    }

    /// The swing of a layer, if it has one.
    pub(in crate::battle) fn swing_mut(&mut self, layer: usize) -> Option<&mut ActiveSwing> {
        self.swings_mut().nth(layer)
    }

    /// The swings of the unit.
    pub(in crate::battle) fn swings_mut(&mut self) -> impl Iterator<Item = &mut ActiveSwing> {
        let layers = self.scope.unit_mut().layers_mut();
        layers.filter_map(|layer| layer.swing.as_mut())
    }

    /// Receives a hit, and gives what it adds to the burst of the attacker.
    pub(in crate::battle) fn receive(
        &mut self,
        rules: &BattleRules,
        report: HitReport,
    ) -> Result<f32, BattleError> {
        let only_touches = report.strike.only_touches;
        let state = self.scope.unit_mut();
        state.hit = Some(report);
        state.burst.given = 0.0;
        self.apply_hit(rules, &rules.on_touch)?;
        if !only_touches {
            self.apply_hit(rules, &rules.hit_worth)?;
            self.apply_hit(rules, &rules.hit_damage)?;
            self.apply_hit(rules, &rules.on_hit)?;
            self.apply_hit(rules, &rules.reaction)?;
            for script in &rules.scripts {
                script.on_hit(&rules.engine, &mut self.scope)?;
            }
        }
        self.follow_conditions(rules)?;
        Ok(self.state().burst.given)
    }

    /// Hit points that something of the unit loses when it is struck, as if the unit was.
    pub(in crate::battle) fn withstand(
        &mut self,
        rules: &BattleRules,
        report: HitReport,
    ) -> Result<f32, BattleError> {
        self.pass_hit(rules, report, &[&rules.hit_worth, &rules.hit_damage])?;
        Ok(self.state().damage)
    }

    /// Hit points that an obstacle loses when the unit hits it.
    pub(in crate::battle) fn break_down(
        &mut self,
        rules: &BattleRules,
        report: HitReport,
    ) -> Result<f32, BattleError> {
        self.pass_hit(rules, report, &[&rules.hit_worth, &rules.obstacle_damage])?;
        Ok(self.state().damage)
    }

    /// Stands a hit on its body while it guards itself, and tells what that gives to the burst of the attacker.
    pub(in crate::battle) fn parry(
        &mut self,
        rules: &BattleRules,
        report: HitReport,
    ) -> Result<f32, BattleError> {
        self.scope.unit_mut().burst.given = 0.0;
        self.pass_hit(
            rules,
            report,
            &[&rules.hit_worth, &rules.hit_damage, &rules.on_hit],
        )?;
        Ok(self.state().burst.given)
    }

    /// Stands a hit on something that guards it, which may be too much for its guard.
    pub(in crate::battle) fn guard(
        &mut self,
        rules: &BattleRules,
        report: HitReport,
    ) -> Result<(), BattleError> {
        let lists = [
            &rules.hit_worth,
            &rules.hit_damage,
            &rules.on_guard,
            &rules.reaction,
        ];
        self.pass_hit(rules, report, &lists)
    }

    /// Applies some rules to a hit, which the unit only remembers if it reacts to it.
    fn pass_hit(
        &mut self,
        rules: &BattleRules,
        report: HitReport,
        lists: &[&AssignmentList],
    ) -> Result<(), BattleError> {
        let state = self.scope.unit_mut();
        let last = state.hit.replace(report);
        let asked = state.interruption.take();
        let asked_form = state.interruption_form.take();
        let results = lists.iter().map(|list| self.apply_hit(rules, list));
        let result = results.collect::<Result<(), _>>();
        let state = self.scope.unit_mut();
        if state.interruption.is_none() {
            state.hit = last;
            state.interruption = asked;
            state.interruption_form = asked_form;
        }
        result?;
        Ok(())
    }

    /// Learns that a hit has reached another unit.
    pub(in crate::battle) fn give(
        &mut self,
        rules: &BattleRules,
        report: HitReport,
    ) -> Result<(), BattleError> {
        self.scope.unit_mut().strike = Some(report);
        self.apply_hit(rules, &rules.on_strike)?;
        for script in &rules.scripts {
            script.on_strike(&rules.engine, &mut self.scope)?;
        }
        Ok(())
    }

    /// Takes back the hit points its hits have given it, unless it has none left.
    pub(in crate::battle) fn regain(&mut self) {
        let state = self.scope.unit_mut();
        let regained = std::mem::take(&mut state.regained);
        if state.health > 0.0 {
            state.health = (state.health + regained).min(state.maximum_health);
        }
    }

    /// Learns that a unit it has defeated explodes.
    pub(in crate::battle) fn rejoice(&mut self, rules: &BattleRules) -> Result<(), BattleError> {
        rules.on_kill.apply(&rules.engine, &mut self.scope)?;
        Ok(())
    }

    /// Defeats the unit if it has no hit points left, and tells whether it has just happened.
    /// One that has never had any stands until something hits it.
    pub(in crate::battle) fn is_newly_defeated(&mut self) -> bool {
        let is_hollow = self.is_hollow();
        let state = self.scope.unit_mut();
        let is_empty = state.health <= 0.0 && (!is_hollow || state.hit.is_some());
        let is_new = !state.is_defeated && is_empty;
        state.is_defeated |= is_new;
        is_new
    }

    /// Learns that another unit has just been defeated.
    pub(in crate::battle) fn see_fall(&mut self, fallen: FallenUnit) {
        self.scope.unit_mut().fallen.push(fallen);
    }
}
