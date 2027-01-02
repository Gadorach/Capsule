use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::definition::common::DefinitionId;
use glam::Vec3;
use rhai::ImmutableString;

use super::{BattleUnit, CastAction, NewBody};
use crate::battle::{BattleError, BattleRules};
use crate::unit::{AnimationState, ArrivalState, LayerState, UnitPose, UnitProfile};

impl BattleUnit {
    /// Forms ready for this slot, including its bench and both seats of a fusion.
    pub fn prepared_forms(&self) -> impl Iterator<Item = &Arc<UnitProfile>> {
        self.scope.prepared_forms()
    }

    pub(in crate::battle) fn prepare_forms(&mut self, forms: &[Arc<UnitProfile>]) {
        for form in forms {
            self.scope.prepare_form(form, &self.spawn.profile);
        }
    }

    pub(in crate::battle) fn prepared_form(&self, profile: &Arc<UnitProfile>) -> Option<rhai::Dynamic> {
        self.scope.prepared_form(profile)
    }

    pub(in crate::battle) fn inherit_forms(&mut self, previous: &mut Self) {
        self.scope.inherit_forms(&mut previous.scope);
    }

    /// The action a role is for the borg of that name, if that borg has one.
    pub(super) fn action_of_form(
        &self,
        rules: &BattleRules,
        profiles: &BTreeMap<DefinitionId, Arc<UnitProfile>>,
        name: &str,
        role: &ImmutableString,
    ) -> Result<Option<CastAction>, BattleError> {
        let id = name.parse::<DefinitionId>().ok();
        let form = id.and_then(|id| profiles.get(&id));
        let form = form.ok_or_else(|| BattleError::UnknownForm {
            borg: self.spawn.profile.id.clone(),
            form: name.to_string(),
        })?;
        Ok(CastAction::find(rules, form, role).map(|cast| CastAction {
            form: Some(Arc::clone(form)),
            ..cast
        }))
    }

    /// Turns the unit into another borg.
    ///
    /// It keeps its hit points and its gauge, and has again all its ammunition and its balance.
    /// Its colour is the one it was asked to have, its own one, or the usual one of that borg.
    pub(super) fn turn_into(
        &mut self,
        rules: &BattleRules,
        profile: Arc<UnitProfile>,
    ) -> Result<(), BattleError> {
        self.end_upper(rules)?;
        self.shed_conditions(rules)?;
        let left = self.scope.unit().legs_animation().clone();
        let pose = self.spawn.profile.still(&left);
        self.spawn.profile = profile;
        let profile = &self.spawn.profile;
        let borg = &profile.borg;
        let state = self.scope.unit_mut();
        let asked = state.interruption_colour.take().map(|colour| colour.to_string());
        let mut colours = asked.into_iter().chain([self.first_borg.colour.clone()]);
        let colour = colours.find(|colour| borg.appearances.contains_key(colour));
        self.spawn.colour = colour.unwrap_or_else(|| borg.default_colour.clone());
        state.form = profile.id.as_str().into();
        state.colour = self.spawn.colour.as_str().into();
        state.equip(borg, rules.further_levels.ammunition(&self.spawn));
        // The parts of the two borgs have nothing in common, but its joints leave from where they were.
        state.body = LayerState {
            animation: pose.map_or_else(AnimationState::default, |pose| left.of_other_borg(pose)),
            last_movement: state.body.last_movement,
            ..LayerState::default()
        };
        state.return_of_upper = None;
        state.gun_turns.clear();
        state.turns.clear();
        state.shots.clear();
        state.torso_turn = 0.0;
        state.pitch = 0.0;
        state.tilt = 0.0;
        // It starts from where it is, as if it had not moved.
        state.last_movement = Vec3::ZERO;
        self.pose = Arc::new(UnitPose::new(profile, state));
        self.previous_pose = self.pose.clone();
        self.hanging.reset();
        self.following.reset();
        self.dangling.reset();
        self.streaming.reset();
        let value = self
            .scope
            .prepared_form(profile)
            .unwrap_or_else(|| profile.own_script_value());
        self.scope.set_borg(value);
        self.take_routines(rules)
    }

    /// Makes the unit another borg, which starts the way a new one does.
    pub(in crate::battle) fn become_borg(
        &mut self,
        rules: &BattleRules,
        body: NewBody,
    ) -> Result<(), BattleError> {
        self.spawn.colour = body.colour;
        self.spawn.level = body.level;
        self.scope.unit_mut().level = body.level;
        self.turn_into(rules, body.profile)?;
        let state = self.scope.unit_mut();
        // Another borg comes, which leaves no pose.
        state.body.animation = AnimationState::default();
        state.health = body.health;
        state.maximum_health = body.maximum_health;
        state.arrival = Some(ArrivalState::of_change(rules.definition.force.change.clone()));
        let usual = &rules.definition.first_action;
        let first = [&body.first, usual]
            .into_iter()
            .find_map(|role| CastAction::find(rules, &self.spawn.profile, &role.into()));
        let first = first.ok_or_else(|| BattleError::MissingRole {
            borg: self.spawn.profile.id.clone(),
            role: usual.clone(),
        })?;
        self.enter(rules, first)?;
        self.stand_in();
        Ok(())
    }
}
