use std::collections::BTreeMap;
use std::fmt::{self, Formatter};
use std::sync::Arc;

use capsule_content::definition::action::Assignments;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::effect::EffectDefinition;
use capsule_content::definition::{AffinityDefinition, DefinitionKind, ExchangeDefinition, RulesDefinition};
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use rhai::Dynamic;
use rhai::serde::to_dynamic;

use super::BattleError;
use super::compiled_condition::CompiledCondition;
use super::compiled_routine::CompiledRoutine;
use super::force::FurtherLevels;
use super::mind::{CompiledMind, MindEngine};
use super::projectile::CompiledBehaviour;
use crate::action::ActionLibrary;
use crate::input::ControlRules;
use crate::script::{
    AssignmentList, AssignmentSource, AssignmentSubject, ModificationScript, ScriptEngine, ScriptError,
    ScriptPlace, UnitUpdates,
};

/// Name of what is on or off among the rules, as the scripts see them.
const ADDITIONS: &str = "additions";

/// The rules of a battle and everything the units can do, compiled.
///
/// They never change, and only their name is written.
pub struct BattleRules {
    pub(super) engine: ScriptEngine,
    pub(super) actions: ActionLibrary,
    pub(super) mind_engine: MindEngine,
    pub(super) minds: BTreeMap<DefinitionId, Arc<CompiledMind>>,
    /// What the projectiles do besides flying.
    pub(super) behaviours: BTreeMap<DefinitionId, Arc<CompiledBehaviour>>,
    /// What the borgs do besides their actions.
    pub(super) routines: BTreeMap<DefinitionId, Arc<CompiledRoutine>>,
    pub(super) affinities: BTreeMap<DefinitionId, AffinityDefinition>,
    /// What is only seen.
    pub(super) effects: BTreeMap<DefinitionId, Arc<EffectDefinition>>,
    pub(super) scripts: Vec<ModificationScript>,
    pub(super) definition: RulesDefinition,
    pub(super) controls: ControlRules,
    pub(super) start: AssignmentList,
    pub(super) tick: UnitUpdates,
    /// What changes right after that, and once more when an action gives way to another one during a tick.
    pub(super) follow: UnitUpdates,
    pub(super) on_action: AssignmentList,
    pub(super) on_arrival: AssignmentList,
    pub(super) hit_worth: AssignmentList,
    pub(super) hit_damage: AssignmentList,
    pub(super) obstacle_damage: AssignmentList,
    pub(super) time: UnitUpdates,
    pub(super) on_touch: AssignmentList,
    pub(super) on_hit: AssignmentList,
    pub(super) on_guard: AssignmentList,
    pub(super) reaction: AssignmentList,
    pub(super) on_strike: AssignmentList,
    pub(super) on_kill: AssignmentList,
    /// What can last on the units.
    pub(super) conditions: BTreeMap<String, CompiledCondition>,
    /// The rules as the scripts see them.
    pub(super) script_value: Dynamic,
    /// What the borgs have at the levels that are not theirs.
    pub(super) further_levels: FurtherLevels,
}

impl fmt::Debug for BattleRules {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("BattleRules").finish_non_exhaustive()
    }
}

impl BattleRules {
    /// Compiles rules of the content, with its actions and its scripts.
    ///
    /// # Errors
    /// Fails when the rules do not exist, or when an expression or a script is not valid.
    pub fn compile(library: &ContentLibrary, id: &DefinitionId) -> Result<Self, BattleError> {
        let key = DefinitionKey {
            kind: DefinitionKind::Rules,
            id: id.clone(),
        };
        let Some(mut definition) = library.rules.get(id).cloned() else {
            return Err(BattleError::UnknownDefinition { key });
        };
        if let Some(exchange) = &definition.exchange
            && !is_open(library, exchange)?
        {
            definition.exchange = None;
        }
        let stray_levels = definition.stray_levels.as_ref();
        let stray_levels = stray_levels.and_then(|id| library.stray_levels.get(id));
        let further_levels = FurtherLevels {
            stray: stray_levels.cloned().unwrap_or_default(),
            growth: definition.level_growth,
        };
        let converted = |source| ScriptError::Conversion {
            place: ScriptPlace {
                definition: key.clone(),
                field: String::new(),
            },
            source,
        };
        let mut script_value = to_dynamic(&definition).map_err(converted)?;
        if let Ok(mut rules) = script_value.as_map_mut() {
            let additions = to_dynamic(library.additions_on()).map_err(converted)?;
            rules.insert(ADDITIONS.into(), additions);
        }
        let engine = ScriptEngine::new();
        let assignments = |assignments: &Assignments, part| {
            let source = AssignmentSource {
                definition: &key,
                part,
                subject: AssignmentSubject::Unit,
            };
            AssignmentList::compile(&engine, &source, assignments)
        };
        let mind_engine = MindEngine::new();
        let minds = library
            .minds
            .iter()
            .map(|(id, mind)| {
                let mind = CompiledMind::compile(&mind_engine, library, id, mind)?;
                Ok((id.clone(), Arc::new(mind)))
            })
            .collect::<Result<_, BattleError>>()?;
        let behaviours = library.behaviours.iter().map(|(id, behaviour)| {
            let behaviour = CompiledBehaviour::compile(&engine, id, behaviour)?;
            Ok((id.clone(), Arc::new(behaviour)))
        });
        let behaviours = behaviours.collect::<Result<_, ScriptError>>()?;
        let conditions = definition.conditions.iter().map(|(name, condition)| {
            let condition = CompiledCondition::compile(&engine, &key, name, condition)?;
            Ok((name.clone(), condition))
        });
        let conditions = conditions.collect::<Result<_, ScriptError>>()?;
        let routines = library.routines.iter().map(|(id, routine)| {
            let routine = CompiledRoutine::compile(&engine, id, routine)?;
            Ok((id.clone(), Arc::new(routine)))
        });
        let routines = routines.collect::<Result<_, ScriptError>>()?;
        Ok(Self {
            conditions,
            controls: ControlRules {
                dead_zone: definition.stick_dead_zone,
                directions: definition.stick_directions,
                push: definition.stick_push,
                jump_wait_ticks: definition.jump_wait_ticks,
            },
            start: assignments(&definition.start, "start")?,
            tick: UnitUpdates::new(assignments(&definition.tick, "tick")?),
            follow: UnitUpdates::new(assignments(&definition.follow, "follow")?),
            on_action: assignments(&definition.on_action, "on_action")?,
            on_arrival: assignments(&definition.on_arrival, "on_arrival")?,
            hit_worth: assignments(&definition.hit_worth, "hit_worth")?,
            hit_damage: assignments(&definition.hit_damage, "hit_damage")?,
            obstacle_damage: assignments(&definition.obstacle_damage, "obstacle_damage")?,
            time: UnitUpdates::new(assignments(&definition.time, "time")?),
            on_touch: assignments(&definition.on_touch, "on_touch")?,
            on_hit: assignments(&definition.on_hit, "on_hit")?,
            on_guard: assignments(&definition.on_guard, "on_guard")?,
            reaction: assignments(&definition.reaction, "reaction")?,
            on_strike: assignments(&definition.on_strike, "on_strike")?,
            on_kill: assignments(&definition.on_kill, "on_kill")?,
            actions: ActionLibrary::compile(&engine, &library.actions, (&key, &definition.transitions))?,
            scripts: ModificationScript::compile_all(&engine, &library.modifications.loaded)?,
            mind_engine,
            minds,
            behaviours,
            routines,
            affinities: library.affinities.clone(),
            effects: library
                .effects
                .iter()
                .map(|(id, effect)| (id.clone(), Arc::new(effect.clone())))
                .collect(),
            engine,
            definition,
            script_value,
            further_levels,
        })
    }

    /// Accelerates common stock unit updates on the Vita. Other rules keep
    /// using the script engine. Call once, before sharing the rules.
    pub fn optimize_unit_updates(&mut self) -> bool {
        self.engine.native_updates = UnitUpdates::optimize(
            &self.definition,
            &mut self.engine,
            &mut self.tick,
            &mut self.follow,
            &mut self.time,
        );
        self.engine.native_updates
    }

    /// The rules as they are written.
    #[must_use]
    pub const fn definition(&self) -> &RulesDefinition {
        &self.definition
    }

    /// The rules as the scripts of one unit see them, which they read without any copy.
    ///
    /// Only one thread can read such a value at once.
    pub(super) fn own_script_value(&self) -> Dynamic {
        self.script_value.clone().into_read_only().into_shared()
    }

    /// Steps of the battle in a second.
    #[must_use]
    pub const fn tick_rate(&self) -> u32 {
        self.definition.tick_rate
    }
}

/// Whether the players can call another borg of their squads.
fn is_open(library: &ContentLibrary, exchange: &ExchangeDefinition) -> Result<bool, BattleError> {
    let Some(id) = &exchange.addition else {
        return Ok(true);
    };
    let addition = library.additions.get(id);
    let addition = addition.ok_or_else(|| BattleError::UnknownDefinition {
        key: DefinitionKey {
            kind: DefinitionKind::Addition,
            id: id.clone(),
        },
    })?;
    Ok(addition.is_on)
}
