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
use crate::battle::BattleError;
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
        let script = linker
            .link(&mind.uses, &mind.script)
            .map_err(|source| ScriptError::Link {
                place: place(&key, SCRIPT),
                source,
            })?;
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
    pub(super) fn own_tables(&self) -> Dynamic {
        self.tables.clone().into_shared()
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
