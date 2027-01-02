use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use capsule_content::definition::AwaitedUnits;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::obstacle::ObstacleTurns;
use fastrand::Rng;
use rhai::Dynamic;

use super::crowd::Crowd;
use super::effect::{BattleEffects, UnitEffects};
use super::force::{Fusion, Squad, Standstill, TimeStop, UnitSlot, WaveTrack};
use super::late_sounds::LateSounds;
use super::obstacle::ObstacleSet;
use super::passengers::follow_carriers;
use super::projectile::Legacy;
use super::strike::HitSounds;
use super::{
    Afterglow, BattleError, BattleEvent, BattleOutcome, BattleRules, BattleSound, BattleUnit, BurstState,
    Forces, LastBlow, Obstacle, Projectile, TeamState, UnitSpawn, UnitThreads,
};
use crate::arena::Arena;
use crate::input::UnitCommand;
use crate::unit::{ArrivalState, HitReport, UnitId, UnitProfile};

mod blows;
mod choices;
mod hearing;
mod movement;
mod observation;
mod relief;
mod remains;

/// What the turns of the effects are drawn from, which change nothing in the battle.
const EFFECT_SEED: u64 = 0;

#[derive(Default)]
pub(super) struct Profiles {
    loaded: BTreeMap<DefinitionId, Arc<UnitProfile>>,
    // A separate copy for each arrival: Rhai may lock it during parallel ticks.
    ready: Vec<(Arc<UnitProfile>, Dynamic, Dynamic)>,
    // Only one member of a squad acts at once. Keep the read-only borg
    // maps private to that slot so two CPUs never contend for a Rhai lock.
    reserves: BTreeMap<UnitId, Vec<(Arc<UnitProfile>, Dynamic)>>,
    // Keep the replaced constants until teardown. Releasing thousands of
    // strings and nested maps on the arrival tick also blocks the next frame.
    retired: Vec<(Dynamic, Dynamic)>,
}

impl std::ops::Deref for Profiles {
    type Target = BTreeMap<DefinitionId, Arc<UnitProfile>>;
    fn deref(&self) -> &Self::Target {
        &self.loaded
    }
}

impl std::fmt::Debug for Profiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Prepared constants are not simulation state.
        self.loaded.fmt(f)
    }
}

impl Profiles {
    pub(super) fn take_values(
        &mut self,
        profile: &Arc<UnitProfile>,
        previous: Option<&BattleUnit>,
    ) -> Option<(Dynamic, Dynamic)> {
        let i = self.ready.iter().position(|(p, _, _)| Arc::ptr_eq(profile, p))?;
        let (_, borg, rules) = self.ready.swap_remove(i);
        if let Some(unit) = previous {
            self.retired.push(unit.script_constants());
        }
        Some((borg, rules))
    }
}

/// A battle in progress.
///
/// Its `Debug` writes everything a tick can change, and only the name of what never changes.
#[derive(Debug)]
pub struct Battle {
    pub(super) rules: Arc<BattleRules>,
    pub(super) arena: Arc<Arena>,
    obstacles: ObstacleSet,
    pub(super) units: Vec<BattleUnit>,
    /// What each unit belongs to.
    pub(super) slots: Vec<UnitSlot>,
    pub(super) projectiles: Vec<Projectile>,
    /// What the projectiles have left behind and that has not appeared yet.
    legacies: Vec<Legacy>,
    /// What is still seen of the projectiles that are over.
    pub(super) afterglows: Vec<Afterglow>,
    /// Number of things that have been shot since the start.
    shot_count: u64,
    /// Number of swings that have started since the start, those of what is shot included.
    swing_count: u64,
    pub(super) teams: BTreeMap<usize, TeamState>,
    /// The units that become one, or that are one.
    pub(super) fusions: Vec<Fusion>,
    /// Why nothing moves for now, if nothing does.
    pub(super) standstill: Option<Standstill>,
    /// What makes the battle stand still after that.
    pub(super) next_standstills: VecDeque<Standstill>,
    /// The unit for which everyone else stands still, if there is one.
    pub(super) time_stop: Option<TimeStop>,
    /// The units that want the same after that.
    pub(super) next_time_stops: Vec<TimeStop>,
    /// Every borg the units are or can turn into.
    pub(super) profiles: Profiles,
    /// What the battle was started with, if it has a plan.
    pub(super) forces: Option<Forces>,
    /// What comes during the battle.
    pub(super) tracks: Vec<WaveTrack>,
    /// Whether no voice of a unit is heard for now, those to come included.
    pub(super) silences_everyone: bool,
    /// Whether the battle has begun: before, and after its end, nobody plays the units and the time stands.
    is_played: bool,
    /// The units that wait for the end of what the cameras show.
    awaited: AwaitedUnits,
    /// Where the units think and act.
    threads: UnitThreads,
    /// Whether someone whose face appears is speaking.
    pub(super) is_spoken: bool,
    pub(super) clock: Option<BattleClock>,
    pub(super) chance: Rng,
    hits: Vec<HitReport>,
    pub(super) events: Vec<BattleEvent>,
    /// What is heard in the last tick.
    pub(super) sounds: Vec<BattleSound>,
    hit_sounds: HitSounds,
    late_sounds: LateSounds,
    pub(super) effects: BattleEffects,
    pub(super) unit_effects: UnitEffects,
    pub(super) outcome: Option<BattleOutcome>,
    /// What has beaten the first team that lost.
    last_blow: Option<LastBlow>,
    /// Whether a unit has already hit an enemy.
    pub(super) has_struck: bool,
}

/// Boundaries for profiling a tick without putting a clock in the simulation.
#[derive(Clone, Copy, Debug)]
pub enum BattlePhase {
    /// Arrival, effects, targeting and partner setup.
    Prepare,
    /// Computer players' decisions.
    Think,
    /// Unit actions, movement and poses.
    Move,
    /// Projectiles, combat resolution, events and sound requests.
    Resolve,
    /// New shot orders, launches, immediate movement and other unit requests.
    Launch,
    /// Unit separation, carrier movement and fusion.
    Separate,
    /// Movement and separation of existing projectiles.
    Projectiles,
    /// Stage limits, remains, effects and attack counters.
    Stage,
    /// Hit search, damage scripts and explosions.
    Strikes,
}

/// The time a battle can last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleClock {
    /// Ticks left.
    pub ticks: u32,
    /// Team that loses once the time is over, or nothing when nobody wins then.
    pub loser: Option<usize>,
}

impl Battle {
    /// A battle without any unit.
    #[must_use]
    pub fn new(rules: impl Into<Arc<BattleRules>>, arena: Arena) -> Self {
        Self {
            rules: rules.into(),
            arena: Arc::new(arena),
            obstacles: ObstacleSet::default(),
            units: Vec::new(),
            slots: Vec::new(),
            projectiles: Vec::new(),
            legacies: Vec::new(),
            afterglows: Vec::new(),
            shot_count: 0,
            swing_count: 0,
            teams: BTreeMap::new(),
            fusions: Vec::new(),
            standstill: None,
            next_standstills: VecDeque::new(),
            time_stop: None,
            next_time_stops: Vec::new(),
            profiles: Profiles::default(),
            forces: None,
            tracks: Vec::new(),
            silences_everyone: false,
            is_played: true,
            awaited: AwaitedUnits::default(),
            threads: UnitThreads::default(),
            is_spoken: false,
            clock: None,
            chance: Rng::with_seed(0),
            hits: Vec::new(),
            events: Vec::new(),
            sounds: Vec::new(),
            hit_sounds: HitSounds::default(),
            late_sounds: LateSounds::default(),
            effects: BattleEffects::new(EFFECT_SEED),
            unit_effects: UnitEffects::default(),
            outcome: None,
            last_blow: None,
            has_struck: false,
        }
    }

    /// Adds borgs the units can be or turn into.
    pub fn add_profiles(&mut self, profiles: impl IntoIterator<Item = Arc<UnitProfile>>) {
        let profiles = profiles.into_iter();
        self.profiles
            .loaded
            .extend(profiles.map(|profile| (profile.id.clone(), profile)));
    }

    /// All loaded modes and fusion roles reachable from this profile.
    /// Include the original for the return trip. Most borgs have no forms.
    #[must_use]
    pub fn fighter_forms(&self, profile: &Arc<UnitProfile>) -> Vec<Arc<UnitProfile>> {
        if profile.borg.forms.is_empty() && profile.borg.fusion.is_none() {
            return Vec::new();
        }
        let mut forms = vec![profile.clone()];
        let mut index = 0;
        while index < forms.len() {
            let current = forms[index].clone();
            index += 1;
            // Either partner may be the driver, depending on player control.
            let fusions = current
                .borg
                .fusion
                .iter()
                .flat_map(|f| f.with.values())
                .flat_map(|pair| [&pair.into, &pair.rider]);
            for id in current.borg.forms.values().chain(fusions) {
                if let Some(next) = self.profiles.get(id)
                    && !forms.iter().any(|p| Arc::ptr_eq(p, next))
                {
                    forms.push(next.clone());
                }
            }
        }
        forms
    }

    /// Prepares private script constants for up to `limit` upcoming wave
    /// arrivals during loading. No unit is created or random number drawn.
    pub fn prepare_wave_units(&mut self, limit: usize) -> usize {
        self.profiles.ready.clear();
        self.profiles.retired.clear();
        self.profiles.reserves.clear();
        for id in self.tracks.iter().flat_map(WaveTrack::upcoming).take(limit) {
            if let Some(profile) = self.profiles.loaded.get(id) {
                self.profiles.ready.push((
                    profile.clone(),
                    profile.own_script_value(),
                    self.rules.own_script_value(),
                ));
            }
        }
        self.profiles.ready.len()
    }

    /// Interleave the benches for preloading: first reserve of each squad,
    /// then second, etc. The actual arrival order depends on the battle.
    pub fn reserves_in_order(&self) -> impl Iterator<Item = &UnitSpawn> {
        self.queued_reserves().map(|(_, member)| member)
    }

    fn queued_reserves(&self) -> impl Iterator<Item = (UnitId, &UnitSpawn)> {
        let mut waiting: Vec<_> = self
            .units()
            .map(|(id, _)| self.waiting(id).map(move |s| (id, s)))
            .collect();
        let mut index = 0;
        std::iter::from_fn(move || {
            for _ in 0..waiting.len() {
                let member = waiting[index].next();
                index = (index + 1) % waiting.len();
                if member.is_some() {
                    return member;
                }
            }
            None
        })
    }

    /// Prepare up to `limit` distinct additional borg maps. Repeated members
    /// of the same squad can reuse a map, including the opening fighter's.
    /// Returns the number of reserve appearances covered by these maps.
    pub fn prepare_reserves(&mut self, limit: usize) -> usize {
        let mut reserves = BTreeMap::new();
        let mut added = 0;
        let mut count = 0;
        for (id, spawn) in self.queued_reserves() {
            let maps = reserves.entry(id).or_insert_with(|| {
                let unit = &self.units[id.0];
                vec![(unit.profile().clone(), unit.borg_value())]
            });
            let profile = &spawn.profile;
            if !maps.iter().any(|(p, _)| Arc::ptr_eq(p, profile))
                && !self.units[id.0].prepared_forms().any(|p| Arc::ptr_eq(p, profile))
            {
                if added == limit {
                    continue;
                }
                maps.push((profile.clone(), profile.own_script_value()));
                added += 1;
            }
            count += 1;
        }
        self.profiles.reserves = reserves;
        count
    }

    /// Puts obstacles on the stage, instead of those it had.
    pub fn place_obstacles(&mut self, obstacles: Vec<Obstacle>) {
        self.obstacles = ObstacleSet::new(obstacles, &mut self.arena);
    }

    /// Makes the groups of the obstacles of the stage come and go from now on.
    pub fn turn_obstacles(&mut self, turns: ObstacleTurns) {
        self.obstacles.take_turns(turns, &mut self.arena);
    }

    /// Adds a unit that comes back each time it is defeated, as long as its team has energy.
    ///
    /// # Errors
    /// Fails when the borg cannot start or a script fails.
    pub fn spawn(&mut self, spawn: UnitSpawn) -> Result<UnitId, BattleError> {
        let force = &self.rules.definition.force;
        let team = TeamState {
            handicap: force.handicap,
            burst: BurstState::new(&self.rules.definition.burst),
            ..TeamState::with_energy(force.energy)
        };
        self.teams.entry(spawn.team).or_insert(team);
        self.add(spawn.clone(), UnitSlot::squad(Squad::new(vec![spawn], true)))
    }

    /// Lets the units play and the time pass, or not.
    pub const fn set_played(&mut self, is_played: bool) {
        self.is_played = is_played;
    }

    /// Chooses the units that wait for the end of what the cameras show, while everything else goes on.
    pub const fn set_awaited(&mut self, awaited: AwaitedUnits) {
        self.awaited = awaited;
    }

    /// Lets what the players already hold in the next tick do nothing until they press it again.
    pub fn forget_presses(&mut self) {
        let units = self.units.iter_mut();
        let played = units.filter(|unit| unit.spawn().mind.is_none());
        played.for_each(BattleUnit::forget_presses);
    }

    /// Chooses where the units think and act, which changes nothing else.
    pub const fn set_threads(&mut self, threads: UnitThreads) {
        self.threads = threads;
    }

    /// Tells whether someone whose face appears is speaking, whom some words of the plan do not interrupt.
    pub const fn set_spoken(&mut self, is_spoken: bool) {
        self.is_spoken = is_spoken;
    }

    /// Tells which units belong to a player who is not there, the machine playing those that have a stand-in.
    pub fn set_absent(&mut self, is_absent: impl Fn(UnitId) -> bool) {
        for (index, unit) in self.units.iter_mut().enumerate() {
            unit.is_absent = is_absent(UnitId(index));
        }
    }

    /// Runs one tick, `command` giving what each unit without a mind is asked to do.
    ///
    /// # Errors
    /// Fails when a script fails.
    pub fn advance(&mut self, command: impl Fn(UnitId) -> UnitCommand) -> Result<(), BattleError> {
        self.advance_observed(command, |_| {})
    }

    /// Runs the same tick as [`Self::advance`], reporting each completed phase.
    ///
    /// # Errors
    /// Fails when a script fails.
    pub fn advance_observed(
        &mut self,
        command: impl Fn(UnitId) -> UnitCommand,
        completed: impl FnMut(BattlePhase),
    ) -> Result<(), BattleError> {
        self.advance_profiled(command, completed, |_| {})
    }

    /// Like [`Self::advance_observed`], with a worker-local notification
    /// before (`true`) and after (`false`) each active AI decision.
    ///
    /// # Errors
    /// Fails when a script fails.
    pub fn advance_profiled(
        &mut self,
        command: impl Fn(UnitId) -> UnitCommand,
        completed: impl FnMut(BattlePhase),
        decision: impl Fn(bool) + Sync,
    ) -> Result<(), BattleError> {
        self.advance_with_jobs(command, completed, decision, || (), |_, _, _| {})
    }

    /// Like [`Self::advance_profiled`], recording a worker-local mark before
    /// each moving unit and passing it back just after that unit acts.
    ///
    /// # Errors
    /// Fails when a script fails.
    pub fn advance_with_jobs<Mark>(
        &mut self,
        command: impl Fn(UnitId) -> UnitCommand,
        mut completed: impl FnMut(BattlePhase),
        decision: impl Fn(bool) + Sync,
        mark: impl Fn() -> Mark + Sync,
        moved: impl Fn(Mark, UnitId, &BattleUnit) + Sync,
    ) -> Result<(), BattleError> {
        self.advance_detailed(
            command,
            |phase| {
                if matches!(
                    phase,
                    BattlePhase::Prepare | BattlePhase::Think | BattlePhase::Move | BattlePhase::Resolve
                ) {
                    completed(phase);
                }
            },
            decision,
            mark,
            moved,
        )
    }

    /// Like [`Self::advance_with_jobs`], with additional boundaries inside
    /// resolution. `Resolve` still marks the end of the entire tick.
    ///
    /// # Errors
    /// Fails when a script fails.
    pub fn advance_detailed<Mark>(
        &mut self,
        command: impl Fn(UnitId) -> UnitCommand,
        mut completed: impl FnMut(BattlePhase),
        decision: impl Fn(bool) + Sync,
        mark: impl Fn() -> Mark + Sync,
        moved: impl Fn(Mark, UnitId, &BattleUnit) + Sync,
    ) -> Result<(), BattleError> {
        self.advance_with_projectiles(command, |phase, _| completed(phase), decision, mark, moved)
    }

    /// Like [`Self::advance_detailed`], also exposing the current projectiles.
    /// At [`BattlePhase::Projectiles`] this includes expired shots, before
    /// new launches and remains are added and finished shots removed.
    ///
    /// # Errors
    /// Fails when a script fails.
    pub fn advance_with_projectiles<Mark>(
        &mut self,
        command: impl Fn(UnitId) -> UnitCommand,
        completed: impl FnMut(BattlePhase, &[Projectile]),
        decision: impl Fn(bool) + Sync,
        mark: impl Fn() -> Mark + Sync,
        moved: impl Fn(Mark, UnitId, &BattleUnit) + Sync,
    ) -> Result<(), BattleError> {
        self.advance_with_contacts(
            command,
            completed,
            decision,
            mark,
            moved,
            (|_, _| (), |_, _, _, _| {}),
        )
    }

    /// Also observe projectile hits on units, including shield contacts that
    /// do not go into [`Self::hits`]. The mark is taken after hit search,
    /// immediately before applying the hit. The shot and victim are observed
    /// after their response, before any expired projectile can be removed.
    /// The report uses the impact point shown on screen. To measure damage, use
    /// the victim's health before and after, including on a multi-hit tick.
    ///
    /// # Errors
    /// Fails when a script fails.
    pub fn advance_with_contacts<Mark, Start>(
        &mut self,
        command: impl Fn(UnitId) -> UnitCommand,
        mut completed: impl FnMut(BattlePhase, &[Projectile]),
        decision: impl Fn(bool) + Sync,
        mark: impl Fn() -> Mark + Sync,
        moved: impl Fn(Mark, UnitId, &BattleUnit) + Sync,
        (begin, contact): (
            impl Fn(&Projectile, &BattleUnit) -> Start,
            impl FnMut(Start, &Projectile, &BattleUnit, &HitReport),
        ),
    ) -> Result<(), BattleError> {
        let is_over = self.outcome.is_some();
        let is_running = self.begin_tick()?;
        for unit in &mut self.units {
            let is_giant = unit.state().arrival.as_ref().is_some_and(ArrivalState::is_giant);
            unit.is_awaited = self.awaited.include(is_giant);
        }
        self.advance_effects();
        if is_running {
            self.effects.rest();
            let debris = &self.rules.definition.obstacles.debris;
            self.obstacles.advance(debris, &mut self.arena);
        }
        self.aim();
        self.introduce_partners();
        completed(BattlePhase::Prepare, &self.projectiles);
        let decisions = self.think(decision)?;
        completed(BattlePhase::Think, &self.projectiles);
        let commands = self.commands(&decisions, command);
        let orders = self.move_units(commands, mark, moved);
        completed(BattlePhase::Move, &self.projectiles);
        let shots = self.follow_units(orders)?;
        completed(BattlePhase::Launch, &self.projectiles);
        let crowd = Crowd {
            arena: &self.arena,
            immovable_weight: self.rules.definition.immovable_weight,
        };
        crowd.separate(&mut self.units);
        crowd.clear(&mut self.units);
        follow_carriers(&mut self.units);
        self.follow_fusions()?;
        self.show_units()?;
        completed(BattlePhase::Separate, &self.projectiles);
        let pulled = self.move_projectiles()?;
        self.separate_shots();
        completed(BattlePhase::Projectiles, &self.projectiles);
        self.keep_units(&pulled);
        for shot in shots {
            self.make_room(&shot);
            self.projectiles.push(shot);
        }
        self.release_remains()?;
        self.follow_effects();
        self.count_attacks();
        completed(BattlePhase::Stage, &self.projectiles);
        self.strike(begin, contact)?;
        self.explode()?;
        completed(BattlePhase::Strikes, &self.projectiles);
        self.follow_bursts(self.is_played && !self.stands_still());
        self.count_defeats();
        self.count_exchanges();
        self.decide();
        if is_running {
            self.bring_back()?;
        }
        self.report_light_fades();
        self.hear_units();
        if is_over {
            self.sounds.clear();
        }
        completed(BattlePhase::Resolve, &self.projectiles);
        Ok(())
    }

    /// Runs one tick in which the units and all they have shot stand still, but not the plan nor the time.
    ///
    /// # Errors
    /// Fails when a borg of the plan cannot start.
    pub fn stand_still(&mut self) -> Result<(), BattleError> {
        self.hits.clear();
        self.begin_tick()?;
        self.follow_bursts(self.is_played && !self.stands_still());
        self.decide();
        Ok(())
    }

    /// Does what the plan and the previous ticks have for this one, and tells whether nothing makes the battle wait.
    fn begin_tick(&mut self) -> Result<bool, BattleError> {
        self.events.clear();
        self.sounds.clear();
        self.note_who_is_waited_for();
        self.follow_time_stop();
        self.follow_standstill();
        let units = &self.units;
        let is_still = |unit: UnitId| units.get(unit.0).is_some_and(|unit| unit.is_still);
        self.sounds.extend(self.late_sounds.advance(is_still));
        self.hit_sounds.advance();
        let is_running = !self.stands_still() && !self.time_is_stopped();
        if is_running {
            self.follow_plan()?;
        }
        Ok(is_running)
    }

    /// Whether the units obey, unless each of them has a reason not to.
    fn lets_play(&self) -> bool {
        self.is_played && self.awaited != AwaitedUnits::Everyone
    }

    /// Lets the units of the winners show that they have won, once they stand still.
    pub fn celebrate(&mut self) {
        let Some(BattleOutcome::Won(winner)) = self.outcome else {
            return;
        };
        let winners = self.units.iter_mut();
        for unit in winners.filter(|unit| unit.state().team == winner) {
            unit.win();
        }
    }
}
