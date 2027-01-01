use std::fmt::{self, Formatter};
use std::sync::Arc;

use capsule_content::definition::common::DefinitionId;
use capsule_script::run::ScriptFunctions;
use rhai::serde::to_dynamic;
use rhai::{Dynamic, Map};

use super::luck::Luck;
use super::scene::Scene;
use super::seen_unit::SeenUnit;
use super::world::World;
use super::{CompiledMind, MindEngine, PlayedUnit};
use crate::battle::UnitSpawn;
use crate::input::UnitCommand;
use crate::script::{ScriptError, write_map};

/// Function of a script that prepares a mind, the first time it plays its unit.
const START: &str = "start";
/// Function of a script that plays the unit for one tick.
const UPDATE: &str = "update";

/// Names the scripts find in `this`.
const ME: &str = "me";
const WORLD: &str = "world";
const COMMAND: &str = "command";
/// What the unit was asked to do a tick ago.
const BEFORE: &str = "before";
const LUCK: &str = "luck";
const BORG: &str = "borg";
const BORG_ID: &str = "borg_id";
const ORDERS: &str = "orders";
const COMMANDER: &str = "commander";
const VALUES: &str = "values";
const TABLES: &str = "tables";
const ADDITIONS: &str = "additions";

/// What the mind of a unit remembers.
#[derive(Clone)]
pub(in crate::battle) struct MindState {
    mind: Arc<CompiledMind>,
    memory: Dynamic,
    functions: ScriptFunctions,
    /// Borg the mind has started with.
    borg: Option<DefinitionId>,
    // A speculative copy. Before the first real decision only `memory`
    // contributes to the digest, including its unadvanced random stream.
    opening: Option<(DefinitionId, Dynamic)>,
}

impl fmt::Debug for MindState {
    /// Writes what changes, all of it.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self {
            mind,
            memory,
            functions: _,
            borg,
            opening: _,
        } = self;
        write!(formatter, "{mind:?} {borg:?} ")?;
        let memory = memory.as_map_ref().map_err(|_| fmt::Error)?;
        let values = memory.iter().map(|(name, value)| (name.as_str(), value));
        write_map(
            values.filter(|(name, _)| ![VALUES, TABLES, ADDITIONS].contains(name)),
            formatter,
        )
    }
}

impl MindState {
    /// The mind of a new unit, `seed` deciding its luck.
    pub(in crate::battle) fn new(
        mind: Arc<CompiledMind>,
        spawn: &UnitSpawn,
        seed: u64,
        native: bool,
    ) -> Result<Self, ScriptError> {
        let orders = to_dynamic(&spawn.orders).map_err(|source| ScriptError::Conversion {
            place: mind.place(ORDERS),
            source,
        })?;
        let commander = spawn.commander.as_ref();
        let commander = commander.map_or(Dynamic::UNIT, |commander| commander.as_str().into());
        let memory = Map::from([
            (LUCK.into(), Dynamic::from(Luck::new(seed))),
            (ORDERS.into(), orders),
            (COMMANDER.into(), commander),
            (VALUES.into(), mind.own_values()),
            (TABLES.into(), mind.own_tables(spawn, native)),
            (ADDITIONS.into(), mind.own_additions()),
            (COMMAND.into(), Dynamic::from(UnitCommand::default())),
        ]);
        Ok(Self {
            functions: mind.functions.clone(),
            mind,
            memory: memory.into(),
            borg: None,
            opening: None,
        })
    }

    pub(in crate::battle) fn prepare_opening(
        &mut self,
        engine: &MindEngine,
        scene: &Arc<Scene>,
        me: PlayedUnit,
    ) -> bool {
        if !self.mind.select_waits || self.borg.is_some() || self.opening.is_some() {
            return false;
        }
        let mut memory = self.memory.clone();
        {
            let Ok(mut map) = memory.as_map_mut() else {
                return false;
            };
            map.insert(ME.into(), Dynamic::from(SeenUnit::new(scene, me.id)));
            map.insert(BORG.into(), me.borg_value);
            map.insert(BORG_ID.into(), me.borg.as_str().into());
        }
        if self
            .functions
            .call(&engine.engine, &mut memory, "prepare_opening", [])
            .is_err()
        {
            return false;
        }
        // Never retain the loading scene through a SeenUnit.
        if let Ok(mut map) = memory.as_map_mut() {
            map.remove(ME);
            map.remove(BORG);
        }
        self.opening = Some((me.borg.clone(), memory));
        true
    }

    /// What the unit is asked to do in this tick.
    ///
    /// The mind starts again when the unit has become another borg.
    pub(in crate::battle) fn think(
        &mut self,
        engine: &MindEngine,
        scene: &Arc<Scene>,
        me: PlayedUnit,
    ) -> Result<UnitCommand, ScriptError> {
        let prepared = if let Some((borg, memory)) = self.opening.take()
            && &borg == me.borg
        {
            self.memory = memory;
            true
        } else {
            false
        };
        let before = self.remember(COMMAND, Dynamic::from(UnitCommand::default()));
        self.remember(BEFORE, before.unwrap_or_default());
        self.remember(ME, Dynamic::from(SeenUnit::new(scene, me.id)));
        self.remember(WORLD, Dynamic::from(World(Arc::clone(scene))));
        if self.borg.as_ref() != Some(me.borg) {
            self.borg = Some(me.borg.clone());
            self.remember(BORG, me.borg_value);
            self.remember(BORG_ID, me.borg.as_str().into());
            self.call(engine, if prepared { "finish_opening" } else { START })?;
        }
        self.call(engine, UPDATE)?;
        self.remember(ME, Dynamic::UNIT);
        self.remember(WORLD, Dynamic::UNIT);
        let memory = self.memory.as_map_ref();
        let command = memory.ok().and_then(|memory| {
            memory
                .get(COMMAND)?
                .read_lock::<UnitCommand>()
                .map(|command| *command)
        });
        Ok(command.unwrap_or_default())
    }

    /// Keeps a value for the script, and gives the one it replaces.
    fn remember(&mut self, name: &str, value: Dynamic) -> Option<Dynamic> {
        let mut memory = self.memory.as_map_mut().ok()?;
        memory.insert(name.into(), value)
    }

    fn call(&mut self, engine: &MindEngine, function: &str) -> Result<(), ScriptError> {
        let result = self
            .functions
            .call(&engine.engine, &mut self.memory, function, []);
        match result {
            Ok(_) => Ok(()),
            Err(source) => Err(ScriptError::Evaluation {
                place: self.mind.place(function),
                source,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::DefinitionKind;
    use capsule_content::layer::DefinitionKey;

    use super::*;
    use crate::battle::mind::test_scene::two_floors;
    use crate::unit::UnitId;

    fn borg(name: &str) -> DefinitionId {
        name.parse().expect("a valid name")
    }

    /// Lets a mind play the borg of a name for a tick.
    fn think(
        mind: &mut MindState,
        engine: &MindEngine,
        scene: &Arc<Scene>,
        name: &str,
    ) -> Result<UnitCommand, ScriptError> {
        let me = PlayedUnit {
            id: UnitId(0),
            borg: &borg(name),
            borg_value: Dynamic::UNIT,
        };
        mind.think(engine, scene, me)
    }

    fn mind(engine: &MindEngine, script: &str) -> MindState {
        let key = DefinitionKey {
            kind: DefinitionKind::Mind,
            id: borg("dancer"),
        };
        let script = engine.engine.compile(script).expect("a valid script");
        let mind = CompiledMind {
            functions: ScriptFunctions::new(&engine.engine, script),
            values: Dynamic::UNIT,
            tables: Dynamic::UNIT,
            select_waits: false,
            additions: Dynamic::UNIT,
            key,
        };
        let memory = Map::from([(COMMAND.into(), Dynamic::from(UnitCommand::default()))]);
        MindState {
            functions: mind.functions.clone(),
            mind: Arc::new(mind),
            memory: memory.into(),
            borg: None,
            opening: None,
        }
    }

    #[test]
    fn a_mind_starts_once_and_remembers() {
        let engine = MindEngine::new();
        let script = "
            fn start() { this.count = 10; }
            fn update() { this.count += 1; this.command.jump = this.count == 12; }
        ";
        let mut mind = mind(&engine, script);
        let scene = two_floors();
        let jumps: Vec<bool> = (0..3)
            .map(|_| {
                think(&mut mind, &engine, &scene, "walker")
                    .expect("no failure")
                    .jump
            })
            .collect();
        assert_eq!(jumps, [false, true, false]);
    }

    #[test]
    fn a_mind_knows_what_it_asked_for_a_tick_ago() {
        let engine = MindEngine::new();
        let script = "
            fn start() {}
            fn update() { this.command.attack = !this.before.attack; }
        ";
        let mut mind = mind(&engine, script);
        let scene = two_floors();
        let attacks: Vec<bool> = (0..4)
            .map(|_| {
                think(&mut mind, &engine, &scene, "walker")
                    .expect("no failure")
                    .attack
            })
            .collect();
        assert_eq!(attacks, [true, false, true, false]);
    }

    #[test]
    fn a_mind_starts_again_as_another_borg() {
        let engine = MindEngine::new();
        let script = r#"
            fn start() { this.count = 0; }
            fn update() { this.count += 1; this.command.jump = this.count == 1 && this.borg_id == "flyer"; }
        "#;
        let mut mind = mind(&engine, script);
        let scene = two_floors();
        let jumps = ["walker", "walker", "flyer", "flyer"]
            .map(|name| think(&mut mind, &engine, &scene, name).expect("no failure").jump);
        assert_eq!(jumps, [false, false, true, false]);
    }

    #[test]
    fn a_mind_gives_the_battle_back() {
        let engine = MindEngine::new();
        let mut mind = mind(&engine, "fn start() {} fn update() { this.world.top; }");
        let scene = two_floors();
        think(&mut mind, &engine, &scene, "walker").expect("no failure");
        assert_eq!(Arc::strong_count(&scene), 1);
    }

    #[test]
    fn a_failure_tells_which_function_of_which_mind() {
        let engine = MindEngine::new();
        let mut mind = mind(&engine, "fn start() {} fn update() { this.nothing_there; }");
        let failure = think(&mut mind, &engine, &two_floors(), "walker").expect_err("a failure");
        let ScriptError::Evaluation { place, .. } = failure else {
            panic!("another failure: {failure}");
        };
        assert_eq!(place.field, UPDATE);
        assert_eq!(place.definition.id.as_str(), "dancer");
    }
}
