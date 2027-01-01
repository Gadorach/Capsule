use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::definition::DefinitionKind;
use capsule_content::definition::borg::BodyDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::trail::TrailDefinition;
use capsule_content::layer::DefinitionKey;
use glam::Vec3;
use rhai::{Dynamic, INT};

use super::compiled_routine::CompiledRoutine;
use super::mind::MindState;
use super::projectile::Performance;
use super::target_lock::TargetLock;
use super::{BattleError, BattleRules, BurstState, Ground, UnitSpawn};
use crate::action::CompiledAction;
use crate::angle::Heading;
use crate::arena::Arena;
use crate::input::{InputTracker, Presses, UnitCommand, UnitInput};
use crate::luck::Luck;
use crate::script::UnitScope;
use crate::unit::{
    Aimable, ArrivalState, BodyMotion, FeetLift, FootPlanter, OpeningState, ShotOrder, Target, UnitPose,
    UnitProfile, UnitState,
};

mod ammunition;
mod blows;
mod cast_action;
mod casting;
mod contacts;
mod dangling_parts;
mod first_borg;
mod following_parts;
mod following_place;
mod form_change;
mod hanging_joints;
mod lasting_conditions;
mod lasting_sounds;
mod limits;
mod new_body;
mod outline;
mod partnership;
mod presence;
mod requests;
mod routines;
mod showing;
mod stiffness;
mod streaming_parts;

use cast_action::CastAction;
use dangling_parts::DanglingParts;
pub use first_borg::FirstBorg;
use following_parts::FollowingParts;
use hanging_joints::{HangingJoints, HangingSurroundings};
use lasting_sounds::LastingSounds;
pub(super) use new_body::NewBody;
use streaming_parts::StreamingParts;

/// Tempo of a unit nothing hastens or slows.
const USUAL_TEMPO: f32 = 1.0;
const USUAL_STRIDE: f32 = 1.0;

/// A unit of a battle.
#[derive(Debug, Clone)]
pub struct BattleUnit {
    spawn: UnitSpawn,
    first_borg: FirstBorg,
    /// Energy its team loses with it, whatever it turns into.
    cost: f32,
    /// How the machine plays it, or nothing for a player.
    mind: Option<MindState>,
    scope: UnitScope,
    /// Action of the whole body.
    action: Arc<CompiledAction>,
    /// Action of the upper body.
    upper_action: Option<Arc<CompiledAction>>,
    input: InputTracker,
    /// Buttons pressed since the last step of its own time.
    missed: Presses,
    lock: TargetLock,
    pose: Arc<UnitPose>,
    /// The pose a tick ago.
    previous_pose: Arc<UnitPose>,
    /// Where it was a tick ago.
    previous_place: Vec3,
    /// Where it was a tick before that.
    earlier_place: Vec3,
    /// How high its feet were then.
    previous_feet: f32,
    /// Whether something has pushed it since its last movement.
    is_displaced: bool,
    hanging: HangingJoints,
    /// Direction it looked at a tick ago.
    previous_facing: Heading,
    following: FollowingParts,
    dangling: DanglingParts,
    streaming: StreamingParts,
    lasting_sounds: LastingSounds,
    /// What its borg does besides its actions.
    routines: Vec<Arc<CompiledRoutine>>,
    /// Whether it waits while other units show what they do.
    pub(super) is_still: bool,
    /// Whether the player it belongs to is not there.
    pub(super) is_absent: bool,
    /// Whether it waits for the end of what a camera shows before it is played, once it has just come.
    pub(super) is_awaited: bool,
    /// Whether a hit or its slowness has kept it from doing anything in this tick.
    is_held: bool,
    /// Whether its upper body has freed its legs, which still finish the movement of the tick.
    frees_legs: bool,
}

impl BattleUnit {
    /// Puts a unit in its first action, `seed` deciding its luck.
    pub(super) fn new(
        rules: &BattleRules,
        spawn: UnitSpawn,
        seed: u64,
        prepared: Option<(Dynamic, Dynamic)>,
    ) -> Result<Self, BattleError> {
        let role = &rules.definition.first_action;
        let cast = CastAction::find(rules, &spawn.profile, &role.into()).ok_or_else(|| {
            BattleError::MissingRole {
                borg: spawn.profile.id.clone(),
                role: role.clone(),
            }
        })?;
        Self::acting(rules, spawn, seed, cast, prepared)
    }

    /// Puts a unit in an action, `seed` deciding its luck.
    fn acting(
        rules: &BattleRules,
        spawn: UnitSpawn,
        seed: u64,
        cast: CastAction,
        prepared: Option<(Dynamic, Dynamic)>,
    ) -> Result<Self, BattleError> {
        let borg = &spawn.profile.borg;
        let health = spawn.health(&rules.further_levels)?;
        let mut state = UnitState {
            position: spawn.position,
            facing: spawn.facing,
            heading: spawn.facing,
            level: spawn.level,
            team: spawn.team,
            is_first: spawn.is_first,
            health,
            maximum_health: health,
            tempo: USUAL_TEMPO,
            reload_tempo: USUAL_TEMPO,
            clip_tempo: USUAL_TEMPO,
            stride: USUAL_STRIDE,
            arrival: spawn.arrival.clone().map(ArrivalState::new),
            form: spawn.profile.id.as_str().into(),
            colour: spawn.colour.as_str().into(),
            luck: Luck::with_seed(seed),
            ..UnitState::default()
        };
        state.equip(borg, rules.further_levels.ammunition(&spawn));
        let mind = spawn.mind.as_ref().or(spawn.stand_in.as_ref()).map(|id| {
            let mind = rules.minds.get(id).cloned();
            let mind = mind.ok_or_else(|| BattleError::UnknownDefinition {
                key: DefinitionKey {
                    kind: DefinitionKind::Mind,
                    id: id.clone(),
                },
            })?;
            MindState::new(mind, &spawn, seed, rules.engine.native_updates).map_err(BattleError::from)
        });
        let first_borg = FirstBorg::new(&spawn);
        let cost = spawn.cost(&rules.definition.force);
        let pose = Arc::new(UnitPose::new(&spawn.profile, &state));
        state.turn_guns(borg, &rules.definition.joints, &pose);
        let (borg_value, rule_value) =
            prepared.unwrap_or_else(|| (spawn.profile.own_script_value(), rules.own_script_value()));
        let mut unit = Self {
            mind: mind.transpose()?,
            scope: UnitScope::new(&rules.engine, state, borg_value, rule_value),
            action: Arc::clone(&cast.action),
            upper_action: None,
            input: InputTracker::default(),
            missed: Presses::default(),
            lock: TargetLock::default(),
            previous_pose: pose.clone(),
            previous_place: spawn.position,
            earlier_place: spawn.position,
            previous_feet: spawn.position.y,
            is_displaced: false,
            previous_facing: spawn.facing,
            pose,
            hanging: HangingJoints::default(),
            following: FollowingParts::default(),
            dangling: DanglingParts::default(),
            streaming: StreamingParts::default(),
            lasting_sounds: LastingSounds::default(),
            routines: Vec::new(),
            is_still: false,
            is_absent: false,
            is_awaited: false,
            is_held: false,
            frees_legs: false,
            first_borg,
            cost,
            spawn,
        };
        rules.start.apply(&rules.engine, &mut unit.scope)?;
        unit.take_routines(rules)?;
        for script in &rules.scripts {
            script.on_start(&rules.engine, &mut unit.scope)?;
        }
        unit.enter(rules, cast)?;
        unit.pose = Arc::new(UnitPose::new(&unit.spawn.profile, unit.scope.unit()));
        unit.previous_pose = unit.pose.clone();
        Ok(unit)
    }

    /// The borg of the unit.
    #[must_use]
    pub const fn profile(&self) -> &Arc<UnitProfile> {
        &self.spawn.profile
    }

    /// The borg of the unit as its scripts see it.
    pub(super) fn borg_value(&self) -> Dynamic {
        self.scope.borg()
    }

    pub(super) fn script_constants(&self) -> (Dynamic, Dynamic) {
        (self.scope.borg(), self.scope.rules())
    }

    pub(super) fn scope_rules(&self) -> Dynamic {
        self.scope.rules()
    }

    /// A value the scripts of the rules keep for the unit.
    #[must_use]
    pub fn memory(&self, name: &str) -> Option<&Dynamic> {
        self.scope.memory().get(name)
    }

    /// What the unit is, and how it entered the battle.
    #[must_use]
    pub const fn spawn(&self) -> &UnitSpawn {
        &self.spawn
    }

    /// What its defeat counts as.
    #[must_use]
    pub const fn first_borg(&self) -> &FirstBorg {
        &self.first_borg
    }

    /// Energy its team loses with it, whatever it turns into.
    #[must_use]
    pub const fn cost(&self) -> f32 {
        self.cost
    }

    /// Whether it has come without any hit points, as the borgs of some levels that no battle gives do.
    pub(super) fn is_hollow(&self) -> bool {
        self.state().maximum_health <= 0.0
    }

    /// What changes in the unit.
    #[must_use]
    pub fn state(&self) -> &UnitState {
        self.scope.unit()
    }

    /// Pace of the colours added to the unit: a hit that holds it almost stops them.
    #[must_use]
    pub fn glow_pace(&self, rules: &BattleRules) -> f32 {
        let state = self.state();
        if self.is_still {
            0.0
        } else if state.freeze_ticks > 0 {
            rules.definition.held_pace
        } else {
            state.tempo * state.body.pace
        }
    }

    /// Where every joint of the unit is.
    #[must_use]
    pub fn pose(&self) -> &UnitPose {
        &self.pose
    }

    /// Keep a snapshot for projectiles without copying all of the joints.
    pub(super) fn shared_pose(&self) -> Arc<UnitPose> {
        Arc::clone(&self.pose)
    }

    /// Where every joint of the unit was a tick ago.
    pub(super) fn previous_pose(&self) -> &UnitPose {
        &self.previous_pose
    }

    /// The mind that plays the unit now, which it lacks until it is given back.
    pub(super) fn take_mind(&mut self) -> Option<MindState> {
        let is_needed = self.spawn.mind.is_some() || self.is_absent;
        self.mind.take_if(|_| is_needed)
    }

    /// Gives the mind that has been taken back to the unit.
    pub(super) fn give_mind(&mut self, mind: Option<MindState>) {
        self.mind = mind.or_else(|| self.mind.take());
    }

    /// Whether a player plays the unit.
    pub(super) const fn is_played(&self) -> bool {
        self.spawn.mind.is_none()
    }

    /// Whether the unit follows what it is asked to do.
    pub(super) fn is_ready(&self) -> bool {
        self.is_fighting() && self.state().arrival.is_none() && !self.is_still
    }

    /// Whether the unit still fights.
    #[must_use]
    pub fn is_fighting(&self) -> bool {
        let state = self.state();
        !state.is_defeated && !state.is_gone
    }

    /// What the unit is asked to do.
    #[must_use]
    pub fn input(&self) -> &UnitInput {
        self.scope.input()
    }

    /// Number of buttons and directions that have just been pressed.
    pub(super) fn press_count(&self) -> INT {
        self.scope.input().presses.into()
    }

    /// What the unit has aimed at until now.
    pub(super) const fn lock(&self) -> TargetLock {
        self.lock
    }

    /// Makes the unit aim at what it has locked among its foes, which answers what it has asked.
    pub(super) fn aim(&mut self, lock: TargetLock, target: Option<Target>, foes: Arc<[Aimable]>) {
        self.lock = lock;
        self.scope.input_mut().target_ask = None;
        let (origin, hips, hips_way) = (self.aim_origin(), self.hips(), self.hips_way());
        let unit = self.scope.unit_mut();
        unit.foes = foes;
        unit.hips = hips;
        unit.hips_way = hips_way;
        unit.aim(target, origin);
    }

    /// Starts the unit with the hit points its borg had left.
    pub(super) fn start_with(&mut self, health: f32) {
        self.scope.unit_mut().health = health;
    }

    /// Makes a borg that takes the place of another one start as tall as that one was, and no taller than itself.
    pub(super) fn start_as_tall_as(&mut self, height: f32) {
        let body = self.body();
        self.scope.unit_mut().size *= (height / body.height).min(1.0);
    }

    /// Notes whether another borg of its squad can take its place.
    pub(super) fn know_reserve(&mut self, has_reserve: bool) {
        self.scope.unit_mut().has_reserve = has_reserve;
    }

    /// Notes that the team of the unit has won.
    pub(super) fn win(&mut self) {
        self.scope.unit_mut().has_won = true;
    }

    /// Makes the unit act for one tick, nobody playing it without `command`, and gives the names of what it shoots.
    ///
    /// It can turn into the borgs of `profiles`.
    pub(super) fn advance(
        &mut self,
        rules: &BattleRules,
        ground: &Ground,
        profiles: &BTreeMap<DefinitionId, Arc<UnitProfile>>,
        command: Option<UnitCommand>,
    ) -> Result<Vec<ShotOrder>, BattleError> {
        let engine = &rules.engine;
        // Keep the joint and part buffers until the new pose is ready.
        // Only a push before planting needs a private copy of the old pose.
        self.previous_pose.clone_from(&self.pose);
        self.earlier_place = self.previous_place;
        self.previous_place = self.state().position;
        self.previous_feet = self.state().feet().y;
        self.previous_facing = self.state().facing;
        let state = self.scope.unit_mut();
        state.chance = state.luck.fraction();
        self.appear(rules)?;
        self.depart(rules);
        let command = command.filter(|_| self.state().arrival.is_none());
        self.scope.unit_mut().is_led = command.is_some();
        self.read_input(rules, command);
        self.follow_interruption(rules, profiles)?;
        let state = self.scope.unit_mut();
        state.reaction_ticks += 1;
        state.elapsed_ticks += 1;
        if self.state().freeze_ticks > 0 {
            self.scope.unit_mut().freeze_ticks -= 1;
        }
        // A hit counts the tick that frees the unit.
        self.is_held = self.state().freeze_ticks > 0;
        if self.is_held {
            self.missed = self.missed.or(*self.scope.input());
            let state = self.scope.unit_mut();
            self.lasting_sounds.go_on(state);
            state.hear_jets(&self.spawn.profile.borg, &rules.definition.sounds);
            self.reload();
            self.decide_held(rules)?;
            self.creep(rules, ground);
            self.scope.unit_mut().follow_steps();
            let shots = self.take_shots();
            self.take_pose(rules, ground.arena, true);
            let state = self.scope.unit_mut();
            state.follow_trails(&self.spawn.profile.borg, &self.pose);
            state.turn_head(&self.spawn.profile.borg, &rules.definition.joints, &self.pose);
            self.hum(rules);
            self.pass_battle_time(rules)?;
            return Ok(shots);
        }
        self.scope.unit_mut().settle();
        self.begin(rules)?;
        self.play();
        if self.action.lands_in_pose {
            self.land_in_pose(rules, ground);
        }
        // What comes back can be shot in the same tick.
        self.reload();
        self.live(rules, profiles)?;
        self.start_wanted();
        self.move_body(rules, ground);
        self.follow_freed_legs(rules)?;
        for script in &rules.scripts {
            script.on_tick(engine, &mut self.scope)?;
        }
        let state = self.scope.unit_mut();
        state.elapsed_ticks = 0;
        state.was_touching_target = false;
        self.start_wanted();
        self.finish_tick(rules, ground.arena)
    }

    /// What follows its actions in a tick: what it lets hear, what it shows and where its joints are.
    ///
    /// It gives the names of what it shoots.
    fn finish_tick(&mut self, rules: &BattleRules, arena: &Arena) -> Result<Vec<ShotOrder>, BattleError> {
        let profile = &self.spawn.profile;
        let state = self.scope.unit_mut();
        state.hear_layers(&profile.borg, &rules.definition.sounds);
        state.follow_steps();
        state.show_layers();
        state.recover_parts(&profile.borg);
        state.shown_parts = UnitPose::shown_parts(profile, state);
        state.openings.values_mut().for_each(OpeningState::pass);
        self.follow_routines(rules)?;
        let profile = &self.spawn.profile;
        let state = self.scope.unit_mut();
        // A routine can keep another weapon than the one the steps name.
        state.grow_parts(&profile.borg);
        state.turn_guns(&profile.borg, &rules.definition.joints, &self.pose);
        state.raise_guns(profile);
        state.layers_mut().for_each(|layer| layer.follow_swing(profile));
        state.fallen.clear();
        let shots = self.take_shots();
        self.take_pose(rules, arena, false);
        let state = self.scope.unit_mut();
        state.follow_trails(&self.spawn.profile.borg, &self.pose);
        state.turn_head(&self.spawn.profile.borg, &rules.definition.joints, &self.pose);
        self.hum(rules);
        self.pass_battle_time(rules)?;
        Ok(shots)
    }

    /// The trails its weapons leave and their places in the world, `share` of a tick after the previous one.
    ///
    /// The places of those that go with it are relative to its first joint.
    pub fn trails(&self, share: f32) -> impl Iterator<Item = (&TrailDefinition, Vec<[Vec3; 2]>)> {
        let borg = &self.spawn.profile.borg;
        let trails = self.state().layers().flat_map(|layer| &layer.trails);
        trails.filter_map(move |(name, trail)| Some((borg.trails.get(name)?, trail.between(share))))
    }

    /// Puts its joints where its layers want them, unless they are those of the unit it is a part of.
    ///
    /// `is_stopped` tells whether a hit stops the unit.
    fn take_pose(&mut self, rules: &BattleRules, arena: &Arena, is_stopped: bool) {
        if self.state().is_carried {
            return;
        }
        let profile = &self.spawn.profile;
        let state = self.scope.unit();
        let planter = FootPlanter {
            arena,
            rules: rules.definition.planting,
            last_feet: self.last_feet(),
            last_rise: self.pose.hip_rise,
            is_stopped,
        };
        let mut pose = UnitPose::planted(profile, state, Some(&planter));
        let surroundings = HangingSurroundings {
            profile,
            state,
            arena,
            is_stopped,
        };
        self.hanging.follow(&mut pose, surroundings);
        self.following.follow(&mut pose, profile, is_stopped);
        self.dangling.follow(&mut pose, profile);
        self.streaming.follow(&mut pose, profile, state.position);
        pose.delay(&profile.skeleton, &self.previous_pose);
        if is_stopped {
            pose.moving_parts.iter_mut().for_each(|part| part.pace = 0.0);
        }
        self.pose = Arc::new(pose);
        let joints = profile.borg.measured_joints.iter();
        let measured = joints.map(|&joint| (joint, self.pose.measure(&self.previous_pose, joint)));
        let measured = measured.collect();
        self.scope.unit_mut().measured = measured;
        self.scope.unit_mut().part_places = self.pose.followed_places(&self.spawn.profile.borg);
    }

    /// Goes on with its action, for as many steps of its own time as the tick lasts.
    ///
    /// The transitions are open at every tick, even when the unit is slowed.
    fn live(
        &mut self,
        rules: &BattleRules,
        profiles: &BTreeMap<DefinitionId, Arc<UnitProfile>>,
    ) -> Result<(), BattleError> {
        let engine = &rules.engine;
        self.follow_ends(rules, profiles)?;
        let steps = self.scope.unit_mut().pass_time();
        let input = *self.scope.input();
        if steps == 0 {
            self.is_held = true;
            self.missed = self.missed.or(input);
            self.follow_transitions(rules, profiles)?;
            self.lasting_sounds.go_on(self.scope.unit_mut());
            return Ok(());
        }
        let missed = std::mem::take(&mut self.missed);
        for step in 0..steps {
            let is_first = step == 0;
            if !is_first {
                self.follow_ends(rules, profiles)?;
            }
            self.scope.unit_mut().drift = 0.0;
            *self.scope.input_mut() = if is_first {
                input.with_presses(missed)
            } else {
                input.held()
            };
            rules
                .tick
                .apply(engine, &mut self.scope, &self.spawn.profile.borg)?;
            rules
                .follow
                .apply(engine, &mut self.scope, &self.spawn.profile.borg)?;
            if is_first {
                *self.scope.input_mut() = input;
                self.follow_transitions(rules, profiles)?;
                *self.scope.input_mut() = input.with_presses(missed);
            }
            self.action.tick.apply(engine, &mut self.scope)?;
            self.follow_late_end(rules, profiles)?;
            if let Some(upper) = self.upper_action.clone() {
                self.with_upper(|scope| upper.tick.apply(engine, scope))?;
            }
            // The next step already sees what this one starts.
            self.start_wanted();
            self.scope
                .unit_mut()
                .layers_mut()
                .for_each(|layer| layer.ticks += 1);
        }
        *self.scope.input_mut() = input;
        self.lasting_sounds.note(self.scope.unit());
        Ok(())
    }

    /// Whether the unit asks its team to burst.
    pub(super) fn calls_burst(&self) -> bool {
        let state = self.state();
        self.is_fighting() && state.arrival.is_none() && state.burst.call > 0
    }

    /// Starts or ends the burst of the unit.
    pub(super) fn set_bursting(&mut self, is_bursting: bool) {
        self.scope.unit_mut().is_bursting = is_bursting;
    }

    /// Learns what its team has gathered, and lets its call for the burst pass.
    pub(super) fn follow_burst(&mut self, team: &BurstState) {
        let burst = &mut self.scope.unit_mut().burst;
        burst.call = burst.call.saturating_sub(1);
        burst.gathered = team.gathered;
        burst.full = team.full;
        burst.is_ready = team.is_ready();
    }

    /// What makes the things the unit has shot do what their behaviours say.
    pub(super) const fn performance<'a>(
        &'a mut self,
        rules: &'a BattleRules,
        arena: &'a Arc<Arena>,
    ) -> Performance<'a> {
        Performance {
            engine: &rules.engine,
            scope: &mut self.scope,
            arena,
            transition_limit: rules.definition.transition_limit,
        }
    }

    /// Lets what the player already holds in the next tick do nothing until it is pressed again.
    pub(super) const fn forget_presses(&mut self) {
        self.input.forget_presses();
    }

    /// Reads what the player or the mind asks.
    fn read_input(&mut self, rules: &BattleRules, command: Option<UnitCommand>) {
        let command = command.filter(|_| !self.state().is_defeated);
        *self.scope.command_mut() = command.unwrap_or_default();
        *self.scope.input_mut() = match command {
            Some(command) => self.input.advance(&command, &rules.controls),
            None => self.input.rest(&rules.controls),
        };
    }

    fn move_body(&mut self, rules: &BattleRules, ground: &Ground) {
        if self.state().is_carried {
            return;
        }
        let body = self.body();
        let motion = self.motion(rules, ground, &body);
        let state = self.scope.unit_mut();
        motion.advance(state);
        motion.lean(state, rules.definition.ground_tilt);
        self.follow_outside_push();
    }

    /// Lands the unit when the pose of the last tick has put its feet under the floor.
    fn land_in_pose(&mut self, rules: &BattleRules, ground: &Ground) {
        if self.state().is_carried {
            return;
        }
        let body = self.body();
        let motion = self.motion(rules, ground, &body);
        motion.land_in_pose(self.scope.unit_mut());
    }

    /// How the unit moves on the ground it has in this tick.
    fn motion<'a>(
        &self,
        rules: &BattleRules,
        ground: &'a Ground,
        body: &'a BodyDefinition,
    ) -> BodyMotion<'a> {
        let borg = &self.spawn.profile.borg;
        let is_limited = self.action.is_limited && self.scope.unit().body.ticks >= self.action.limited_after;
        BodyMotion {
            arena: ground.arena,
            body,
            unit: ground.unit,
            carriers: ground.carriers,
            terminal_speed: borg.movement.gravity.terminal_speed,
            limits: is_limited.then_some(borg.movement.limits),
            steering: self.scope.input().heading,
            feet_lift: self.feet_lift(rules, body),
            steep_slope_slowdown: rules.definition.steep_slope_slowdown,
        }
    }

    /// How high over its place the feet of the unit are, from the pose it has until it moves.
    ///
    /// What is done in the air keeps them there while they touch the floor.
    /// An action that has just started still has the feet of the pose before it.
    fn feet_lift(&self, rules: &BattleRules, body: &BodyDefinition) -> f32 {
        let state = self.state();
        let feet = self.profile().borg.feet.as_ref();
        let feet = feet.filter(|feet| feet.lands && state.flies);
        feet.map_or(0.0, |feet| {
            FeetLift {
                rules: rules.definition.landing,
                feet,
                body,
                state: self.pose.feet,
            }
            .in_pose(&self.pose, state.position.y)
        })
    }

    /// Lets its actions decide what their clips do in the tick that begins.
    fn begin(&mut self, rules: &BattleRules) -> Result<(), BattleError> {
        let engine = &rules.engine;
        self.action.begin.apply(engine, &mut self.scope)?;
        if let Some(upper) = self.upper_action.clone() {
            self.with_upper(|scope| upper.begin.apply(engine, scope))?;
        }
        Ok(())
    }

    /// Goes on with what the unit played at the end of the last tick.
    ///
    /// What it starts in a tick, or because of a hit it has just received, only goes on in the next one.
    fn play(&mut self) {
        let profile = &self.spawn.profile;
        let state = self.scope.unit_mut();
        let tempo = state.tempo * state.clip_tempo;
        for layer in state.layers_mut().filter(|layer| layer.ticks > 0) {
            layer.advance(profile, tempo);
        }
        state.clip_step = Vec3::ZERO;
        if !state.clip_comes_last {
            state.follow_clip();
        }
        state.follow_sides();
        state.follow_stops();
        if let Some(returning) = &mut state.return_of_upper {
            returning.animation.follow(&state.body.animation, tempo);
        }
        state.return_of_upper = state
            .return_of_upper
            .take()
            .filter(|returning| returning.animation.is_blending());
    }

    /// Lets its action go on deciding at the pace of a unit that a hit holds, if it does.
    fn decide_held(&mut self, rules: &BattleRules) -> Result<(), BattleError> {
        let action = Arc::clone(&self.action);
        let Some(condition) = &action.goes_on_held else {
            return Ok(());
        };
        if !condition.is_true(&rules.engine, &mut self.scope)? {
            return Ok(());
        }
        let state = self.scope.unit_mut();
        let paces = (state.tempo, state.clip_tempo);
        state.tempo *= rules.definition.held_pace;
        state.clip_tempo *= rules.definition.held_pace;
        let decided = action.tick.apply(&rules.engine, &mut self.scope);
        let state = self.scope.unit_mut();
        (state.tempo, state.clip_tempo) = paces;
        decided?;
        self.start_wanted();
        Ok(())
    }

    /// Goes on at the pace of a unit that a hit holds, which ends the strikes that hold it again and again.
    fn creep(&mut self, rules: &BattleRules, ground: &Ground) {
        let pace = rules.definition.held_pace;
        let profile = &self.spawn.profile;
        let state = self.scope.unit_mut();
        for layer in state.layers_mut() {
            layer.creep(profile, pace);
        }
        let (tempo, last_movement) = (state.tempo, state.last_movement);
        state.tempo *= pace;
        self.move_body(rules, ground);
        let state = self.scope.unit_mut();
        (state.tempo, state.last_movement) = (tempo, last_movement);
    }
}
