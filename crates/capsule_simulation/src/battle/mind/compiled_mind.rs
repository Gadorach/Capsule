use std::collections::BTreeMap;
use std::fmt::{self, Formatter};

use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{DefinitionKind, MindDefinition};
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use capsule_script::link::Linker;
use capsule_script::run::ScriptFunctions;
use rhai::serde::to_dynamic;
use rhai::{Dynamic, Map};
use serde::Serialize;

use super::MindEngine;
use crate::battle::{BattleError, UnitSpawn};
use crate::script::{ScriptError, ScriptPlace};

const VALUES: &str = "values";
const TABLES: &str = "tables";
const SCRIPT: &str = "script";
const ADDITIONS: &str = "additions";

/// How the machine plays a unit, ready to run.
///
/// It never changes, and only its name is written.
pub(in crate::battle) struct CompiledMind {
    /// Its script, as a new unit starts with it.
    pub(super) functions: ScriptFunctions,
    /// Values of the definition.
    pub(super) values: Dynamic,
    /// Tables the definition asks for.
    pub(super) tables: Dynamic,
    pub(super) select_waits: bool,
    /// Whether each addition is on, by name.
    pub(super) additions: Dynamic,
    /// The definition.
    pub(super) key: DefinitionKey,
}

impl fmt::Debug for CompiledMind {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("CompiledMind").field(&self.key.id).finish()
    }
}

impl CompiledMind {
    /// Compiles a mind.
    pub(in crate::battle) fn compile(
        engine: &MindEngine,
        library: &ContentLibrary,
        id: &DefinitionId,
        mind: &MindDefinition,
    ) -> Result<Self, BattleError> {
        let key = DefinitionKey {
            kind: DefinitionKind::Mind,
            id: id.clone(),
        };
        let linker = Linker {
            engine: &engine.engine,
            scripts: &library.scripts,
            edited: &BTreeMap::new(),
        };
        let mut script = linker
            .link(&mind.uses, &mind.script)
            .map_err(|source| ScriptError::Link {
                place: place(&key, SCRIPT),
                source,
            })?;
        let select_waits =
            stock_waits(library, mind) && install_stock_functions(&engine.engine, &mind.script, &mut script);
        let mut tables = Map::new();
        for (name, id) in &mind.tables {
            let Some(table) = library.free_tables.get(id) else {
                let key = DefinitionKey {
                    kind: DefinitionKind::Table,
                    id: id.clone(),
                };
                return Err(BattleError::UnknownDefinition { key });
            };
            tables.insert(name.into(), converted(&place(&key, TABLES), table)?);
        }
        Ok(Self {
            functions: ScriptFunctions::new(&engine.engine, script),
            values: converted(&place(&key, VALUES), &mind.values)?,
            tables: Dynamic::from_map(tables),
            select_waits,
            additions: converted(&place(&key, ADDITIONS), &library.additions_on())?,
            key,
        })
    }

    /// The values as the script of one unit sees them, which it reads without any copy.
    ///
    /// Only one thread can read such a value at once, and the units think at the same time.
    pub(super) fn own_values(&self) -> Dynamic {
        self.values.clone().into_shared()
    }

    /// The tables as the script of one unit sees them, for the same reason.
    pub(super) fn own_tables(&self, spawn: &UnitSpawn, native: bool) -> Dynamic {
        if native
            && self.select_waits
            && let Some(tables) = self.for_skill(spawn)
        {
            return tables.into_shared();
        }
        self.tables.clone().into_shared()
    }

    // The stock start function selects one commander and one skill. Retain
    // only that row per timer. Its min(skill, idle.len()-1) now selects row
    // zero; the script still makes all random draws in its original order.
    fn for_skill(&self, spawn: &UnitSpawn) -> Option<Dynamic> {
        let tables = self.tables.as_map_ref().ok()?;
        let waits = tables.get("waits")?.as_map_ref().ok()?;
        let values = self.values.as_map_ref().ok()?;
        let fallback = values.get("commander")?.as_immutable_string_ref().ok()?;
        let commander = spawn
            .commander
            .as_ref()
            .map(DefinitionId::as_str)
            .filter(|name| waits.contains_key(*name))
            .unwrap_or(fallback.as_str());
        let kinds = waits.get(commander)?.as_map_ref().ok()?;
        let max = kinds.get("idle")?.as_array_ref().ok()?.len().checked_sub(1)?;
        let level = (spawn.orders.skill as usize).min(max);
        let mut selected = Map::new();
        for (key, rows) in kinds.iter() {
            let row = rows.as_array_ref().ok()?.get(level)?.clone();
            selected.insert(key.clone(), Dynamic::from_array(vec![row]));
        }
        let mut own = Map::new();
        for (name, table) in tables.iter() {
            if name != "waits" {
                own.insert(name.clone(), table.clone());
            }
        }
        own.insert(
            "waits".into(),
            Dynamic::from_map(Map::from([(commander.into(), Dynamic::from_map(selected))])),
        );
        Some(Dynamic::from_map(own))
    }

    /// Whether each addition is on as the script of one unit sees it, for the same reason.
    pub(super) fn own_additions(&self) -> Dynamic {
        self.additions.clone().into_shared()
    }

    /// Where a function of the script is.
    pub(super) fn place(&self, function: &str) -> ScriptPlace {
        place(&self.key, function)
    }
}

// Keep the complete functions for all other states, including form changes.
fn install_stock_functions(engine: &rhai::Engine, text: &str, script: &mut rhai::AST) -> bool {
    let Some(extra) = stock_functions(text).and_then(|s| engine.compile(s).ok()) else {
        return false;
    };
    script.combine(extra);
    true
}

// The stock prefix uses the profile, private random stream and orders.
// Its only live inputs are position and facing (including begin_habit).
// Refresh those at the decision tick before choosing a target. Keep the
// same script for all random draws, on both sides of the split.
fn stock_functions(text: &str) -> Option<String> {
    let (_, start) = text.split_once("fn start() {")?;
    let (setup, decision) = start.split_once("    this.choose_target();")?;
    let (decision, _) = decision.split_once("\n}")?;
    // When the same target remains valid, tracking can run in Rust. Keep
    // altitude, action selection and all their random draws in the script.
    let (_, update) = text.split_once("fn update() {")?;
    let (_, after_tracking) = update.split_once("    this.follow_partner();")?;
    let (after_tracking, _) = after_tracking.split_once("\n}")?;
    Some(format!(
        r#"
        fn prepare_opening() {{{setup}}}
        fn finish_opening() {{
            let place = this.me.position;
            this.start_place = place;
            this.last_place = place;
            this.destination = place;
            this.saved_destination = place;
            this.climb.top = place;
            this.habit_place = place;
            this.view = this.me.facing;
            this.choose_target();{decision}
        }}
        fn after_tracking() {{{after_tracking}
        }}
    "#
    ))
}

// An edited or additional helper could inspect the other rows.
fn stock_waits(library: &ContentLibrary, mind: &MindDefinition) -> bool {
    macro_rules! stock {
        ($($name:literal),*) => {
            [$(($name, include_str!(concat!("../../../../../content/definitions/scripts/", $name, ".rhai")))),*]
        };
    }
    let helpers = stock!(
        "mind_targets",
        "mind_sieges",
        "mind_places",
        "mind_walk",
        "mind_flight",
        "mind_planes",
        "mind_giants",
        "mind_attacks",
        "mind_charge",
        "mind_dodge",
        "mind_partner",
        "mind_habits"
    );
    mind.script == include_str!("../../../../../content/definitions/minds/fighter.rhai")
        && mind.uses.len() == helpers.len()
        && mind.uses.iter().zip(helpers).all(|(id, (name, text))| {
            id.as_str() == name && library.scripts.get(id).is_some_and(|s| s.script == text)
        })
}

fn place(definition: &DefinitionKey, field: &str) -> ScriptPlace {
    ScriptPlace {
        definition: definition.clone(),
        field: field.to_owned(),
    }
}

/// A value as the scripts see it.
fn converted(place: &ScriptPlace, value: &impl Serialize) -> Result<Dynamic, ScriptError> {
    to_dynamic(value).map_err(|source| ScriptError::Conversion {
        place: place.clone(),
        source,
    })
}
