use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::definition::action::{ActionLayer, Motion};
use capsule_content::definition::common::DefinitionId;

use super::BattleUnit;
use super::CastAction;
use crate::action::CompiledAction;
use crate::battle::{BattleError, BattleRules};
use crate::script::UnitScope;
use crate::unit::{ArrivalState, LayerState, SequenceState, UnitProfile, UpperReturn};

/// Role that ends an action of the upper body.
const END_ROLE: &str = "end";
/// Role of the action of legs that become free on the ground.
const STAND_ROLE: &str = "idle";
/// Role of the action of legs that become free in the air.
const FALL_ROLE: &str = "fall";

/// Where a transition leads.
enum WayOut {
    /// To another action.
    Action(CastAction),
    /// To the end of the action of the upper body.
    End,
}

/// How a unit goes from an action to another one.
impl BattleUnit {
    /// Starts the action a hit asked for.
    pub(super) fn follow_interruption(
        &mut self,
        rules: &BattleRules,
        profiles: &BTreeMap<DefinitionId, Arc<UnitProfile>>,
    ) -> Result<(), BattleError> {
        let state = self.scope.unit_mut();
        let form = state.interruption_form.take();
        let Some(role) = state.interruption.take() else {
            return Ok(());
        };
        let action = match form {
            Some(form) => self.action_of_form(rules, profiles, &form, &role)?,
            None => CastAction::find(rules, &self.spawn.profile, &role),
        };
        let Some(action) = action else {
            return Ok(());
        };
        self.scope.unit_mut().reaction_ticks = 0;
        let is_change = action.form.is_some();
        self.end_upper(rules)?;
        self.replace_action(rules, action)?;
        if is_change {
            self.stand_in();
            let change = rules.definition.force.change.clone();
            self.scope.unit_mut().arrival = Some(ArrivalState::of_change(change));
        }
        Ok(())
    }

    /// Takes the ways out by which its actions end by themselves.
    ///
    /// They come before anything else, so that the unit can start something new in the very same tick.
    pub(super) fn follow_ends(
        &mut self,
        rules: &BattleRules,
        profiles: &BTreeMap<DefinitionId, Arc<UnitProfile>>,
    ) -> Result<(), BattleError> {
        self.leave_action(rules, profiles, true)?;
        self.leave_upper_action(rules, profiles, true)?;
        Ok(())
    }

    /// Starts what follows an action that was already over at the end of the last tick.
    pub(super) fn follow_late_end(
        &mut self,
        rules: &BattleRules,
        profiles: &BTreeMap<DefinitionId, Arc<UnitProfile>>,
    ) -> Result<(), BattleError> {
        if !std::mem::take(&mut self.scope.unit_mut().ends_at_once) {
            return Ok(());
        }
        let act = self.state().body.act;
        self.follow_ends(rules, profiles)?;
        if self.state().body.act != act {
            rules
                .follow
                .apply(&rules.engine, &mut self.scope, &self.spawn.profile.borg)?;
        }
        self.follow_transitions(rules, profiles)?;
        if self.state().body.act != act {
            self.action.tick.apply(&rules.engine, &mut self.scope)?;
        }
        Ok(())
    }

    pub(super) fn follow_transitions(
        &mut self,
        rules: &BattleRules,
        profiles: &BTreeMap<DefinitionId, Arc<UnitProfile>>,
    ) -> Result<(), BattleError> {
        for _ in 0..rules.definition.transition_limit {
            // Legs that are about to be freed only finish their movement.
            if !self.leave_action(rules, profiles, false)? || self.frees_legs {
                break;
            }
        }
        for _ in 0..rules.definition.transition_limit {
            if !self.leave_upper_action(rules, profiles, false)? {
                break;
            }
        }
        Ok(())
    }

    /// Takes a way out of its action, one of those that end it by itself or one of the others, and gives whether one is open.
    fn leave_action(
        &mut self,
        rules: &BattleRules,
        profiles: &BTreeMap<DefinitionId, Arc<UnitProfile>>,
        is_end: bool,
    ) -> Result<bool, BattleError> {
        let action = Arc::clone(&self.action);
        let Some(WayOut::Action(next)) = self.way_out(rules, profiles, &action, is_end)? else {
            return Ok(false);
        };
        self.replace_action(rules, next)?;
        // What ended by itself was over a tick ago, so that its legs are already free.
        if is_end {
            self.follow_freed_legs(rules)?;
        }
        Ok(true)
    }

    /// Takes a way out of the action of the upper body, as [`Self::leave_action`] does.
    fn leave_upper_action(
        &mut self,
        rules: &BattleRules,
        profiles: &BTreeMap<DefinitionId, Arc<UnitProfile>>,
        is_end: bool,
    ) -> Result<bool, BattleError> {
        let Some(upper) = self.upper_action.clone() else {
            return Ok(false);
        };
        self.scope.unit_mut().acts_with_upper = true;
        let way_out = self.way_out(rules, profiles, &upper, is_end);
        self.scope.unit_mut().acts_with_upper = false;
        let Some(way_out) = way_out? else {
            return Ok(false);
        };
        self.end_upper(rules)?;
        if let WayOut::Action(next) = way_out {
            self.replace_action(rules, next)?;
        }
        Ok(true)
    }

    /// The first way out that is open and leads to an action the borg has, among those that end the action by itself or
    /// among the others.
    fn way_out(
        &mut self,
        rules: &BattleRules,
        profiles: &BTreeMap<DefinitionId, Arc<UnitProfile>>,
        action: &CompiledAction,
        is_end: bool,
    ) -> Result<Option<WayOut>, BattleError> {
        let is_upper = action.layer == ActionLayer::Upper;
        for (transition, gate) in action.exits(&self.state().layer().stance, is_end) {
            if rules.engine.native_transitions && gate.blocked(&self.scope, &self.spawn.profile.borg) {
                continue;
            }
            if let Some(form) = &transition.form {
                if transition.when.is_true(&rules.engine, &mut self.scope)? {
                    let form = form.name(&rules.engine, &mut self.scope)?;
                    if let Some(next) = self.action_of_form(rules, profiles, &form, &transition.to)? {
                        return Ok(Some(WayOut::Action(next)));
                    }
                }
                continue;
            }
            // Resolve eligibility in script order, but only acquire the
            // action and role for the transition that actually starts.
            let next = if is_upper && transition.to == END_ROLE {
                None
            } else {
                let Some(id) = self.spawn.profile.borg.actions.get(transition.to.as_str()) else {
                    continue;
                };
                let Some(action) = rules.actions.get(id) else {
                    continue;
                };
                // An occupied upper layer keeps playing until it ends.
                if !is_upper && action.layer == ActionLayer::Upper && self.upper_action.is_some() {
                    continue;
                }
                Some(action)
            };
            if transition.when.is_true(&rules.engine, &mut self.scope)? {
                return Ok(Some(match next {
                    None => WayOut::End,
                    Some(action) => WayOut::Action(CastAction {
                        form: None,
                        role: transition.to.clone(),
                        action: Arc::clone(action),
                    }),
                }));
            }
        }
        Ok(None)
    }

    /// Goes from the current action to another one, which only takes the upper body in some cases.
    ///
    /// The legs it frees still have to follow with [`Self::follow_freed_legs`].
    fn replace_action(&mut self, rules: &BattleRules, next: CastAction) -> Result<(), BattleError> {
        let is_upper = next.action.layer == ActionLayer::Upper;
        self.frees_legs = is_upper && next.action.frees_legs(&self.state().body.stance);
        if !is_upper {
            self.action.leave.apply(&rules.engine, &mut self.scope)?;
        }
        if let Some(form) = next.form.clone() {
            self.turn_into(rules, form)?;
        }
        let empty = self
            .state()
            .find_empty_ammunition(&self.spawn.profile.borg, &next.role);
        // What the legs do changes nothing for the upper body that goes on with its attack.
        if is_upper || self.upper_action.is_none() || empty.is_some() {
            self.scope.unit_mut().empty_ammunition = empty;
        }
        self.enter(rules, next)
    }

    /// Lets the legs its upper body has freed stand or fall.
    ///
    /// What was done in the air ends with a fall, even over a floor the feet have just touched.
    pub(super) fn follow_freed_legs(&mut self, rules: &BattleRules) -> Result<(), BattleError> {
        if !std::mem::take(&mut self.frees_legs) {
            return Ok(());
        }
        let state = self.state();
        let role = if state.grounded && !state.flies {
            STAND_ROLE
        } else {
            FALL_ROLE
        };
        match CastAction::find(rules, &self.spawn.profile, &role.into()) {
            Some(cast) => self.replace_action(rules, cast),
            None => Ok(()),
        }
    }

    pub(super) fn enter(&mut self, rules: &BattleRules, cast: CastAction) -> Result<(), BattleError> {
        let CastAction { role, action, .. } = cast;
        let state = self.scope.unit_mut();
        let is_upper = action.layer == ActionLayer::Upper;
        // The legs that played alone lead the body again, and the rest of it joins them.
        let mut parted = None;
        if is_upper {
            let mut animation = match (&state.upper, &state.return_of_upper) {
                (Some(upper), _) => upper.animation.clone(),
                (None, Some(returning)) => returning.animation.clone(),
                (None, None) => state.body.animation.clone(),
            };
            let legs = state.body.legs.as_ref().map(|legs| &legs.animation);
            animation.is_mirrored = legs.unwrap_or(&state.body.animation).is_mirrored;
            state.return_of_upper = None;
            let playing = state.upper.as_ref().unwrap_or(&state.body);
            let left_parts = playing.left_parts.clone();
            let parts = playing.sequence.parts.clone();
            // What the whole body played goes on until the action asks for something else.
            state.upper = Some(LayerState {
                animation,
                left_parts,
                sequence: SequenceState {
                    parts,
                    ..state.body.sequence.clone()
                },
                follows_body: true,
                ..LayerState::default()
            });
        } else {
            if let Some(legs) = state.body.legs.take() {
                let left_parts = state.body.wanted_parts(&self.spawn.profile);
                state.body.sequence = legs.sequence;
                let animation = std::mem::replace(&mut state.body.animation, legs.animation);
                parted = Some((animation, left_parts));
            }
            state.flies = action.motion == Motion::Air;
            state.momentum = state.last_movement;
            state.glide = 0.0;
            state.keeps_ground = false;
            state.clip_goes_ahead = false;
            state.clip_comes_last = false;
            state.stays_put = false;
        }
        state.acts_with_upper = is_upper;
        state.act_count += 1;
        let act = state.act_count;
        let layer = state.layer_mut();
        layer.act = act;
        layer.begin(role, action.name.clone(), action.stance.clone());
        layer.wanted_clip.clone_from(&action.clip);
        let started = self.start_action(rules, &action);
        let state = self.scope.unit_mut();
        state.acts_with_upper = false;
        // The floor it starts from is no landing.
        state.settle();
        state.grounded &= is_upper || !state.flies;
        started?;
        if is_upper {
            self.upper_action = Some(action);
        } else {
            let stance = self.state().body.stance.clone();
            let is_over = |upper: &Arc<CompiledAction>| !upper.goes_with(&stance);
            if self.upper_action.as_ref().is_some_and(is_over) {
                self.end_upper(rules)?;
            }
            let state = self.scope.unit_mut();
            if let Some((animation, left_parts)) = parted.filter(|_| state.upper.is_none()) {
                let returning = UpperReturn::new(animation, left_parts, &state.body.animation);
                state.return_of_upper = Some(returning);
            }
            self.action = action;
        }
        self.start_wanted();
        Ok(())
    }

    fn start_action(&mut self, rules: &BattleRules, action: &CompiledAction) -> Result<(), BattleError> {
        action.enter.apply(&rules.engine, &mut self.scope)?;
        if action.spends_push {
            self.input.spend_push();
        }
        rules.on_action.apply(&rules.engine, &mut self.scope)?;
        for script in &rules.scripts {
            script.on_action(&rules.engine, &mut self.scope, action.name.clone())?;
        }
        Ok(())
    }

    /// Ends the action of the upper body, which comes back to what the legs play.
    pub(super) fn end_upper(&mut self, rules: &BattleRules) -> Result<(), BattleError> {
        let Some(action) = self.upper_action.take() else {
            return Ok(());
        };
        self.with_upper(|scope| action.leave.apply(&rules.engine, scope))?;
        let state = self.scope.unit_mut();
        state.return_of_upper = state.upper.take().map(|upper| {
            let left_parts = upper.wanted_parts(&self.spawn.profile);
            UpperReturn {
                covers_legs: upper.covers_legs,
                ..UpperReturn::new(upper.animation, left_parts, &state.body.animation)
            }
        });
        Ok(())
    }

    /// Runs something whose expressions act on the upper body.
    pub(super) fn with_upper<Failure>(
        &mut self,
        run: impl FnOnce(&mut UnitScope) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        self.scope.unit_mut().acts_with_upper = true;
        let result = run(&mut self.scope);
        self.scope.unit_mut().acts_with_upper = false;
        result
    }

    pub(super) fn start_wanted(&mut self) {
        self.scope.unit_mut().start_wanted(&self.spawn.profile);
    }
}
