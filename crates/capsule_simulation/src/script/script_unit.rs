use rhai::{Dynamic, Engine, Map};

use super::UnitScope;
use super::script_engine::{BORG, INPUT, MEMORY, RULES, register_fields};
use crate::input::UnitInput;
use crate::unit::{UnitState, unit_fields};

/// A unit as the scripts of the mods see it, through `this`.
#[derive(Debug, Clone)]
pub(crate) struct ScriptUnit {
    pub(crate) state: UnitState,
    pub(crate) memory: Map,
    input: UnitInput,
    borg: Dynamic,
    rules: Dynamic,
}

impl ScriptUnit {
    /// Copies a unit.
    pub(crate) fn new(unit: &UnitScope) -> Self {
        Self {
            state: unit.unit().clone(),
            memory: unit.memory().clone(),
            input: *unit.input(),
            borg: unit.borg(),
            rules: unit.rules(),
        }
    }

    /// Lets the scripts use a unit.
    pub(super) fn register(engine: &mut Engine) {
        engine
            .register_type_with_name::<Self>("BattleUnit")
            .register_get(INPUT, |unit: &mut Self| unit.input)
            .register_get(BORG, |unit: &mut Self| unit.borg.clone())
            .register_get(RULES, |unit: &mut Self| unit.rules.clone())
            .register_get(MEMORY, |unit: &mut Self| unit.memory.clone())
            .register_set(MEMORY, |unit: &mut Self, memory: Map| unit.memory = memory);
        register_fields::<Self, UnitState>(engine, unit_fields());
    }
}

impl AsRef<UnitState> for ScriptUnit {
    fn as_ref(&self) -> &UnitState {
        &self.state
    }
}

impl AsMut<UnitState> for ScriptUnit {
    fn as_mut(&mut self) -> &mut UnitState {
        &mut self.state
    }
}
