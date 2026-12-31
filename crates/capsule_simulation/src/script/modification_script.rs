use std::fs;
use std::path::PathBuf;

use capsule_content::modification::Modification;
use rhai::{AST, CallFnOptions, Dynamic, FuncArgs, ImmutableString, Scope};

use super::{ScriptEngine, ScriptError, ScriptUnit, UnitScope};

/// Called when a unit appears.
const ON_START: Hook = Hook {
    function: "on_start",
    parameters: 0,
};
/// Called for every unit at every tick, after it moved.
const ON_TICK: Hook = Hook {
    function: "on_tick",
    parameters: 0,
};
/// Called when a unit starts an action, whose name is given.
const ON_ACTION: Hook = Hook {
    function: "on_action",
    parameters: 1,
};

/// Called for a unit another one has just hit.
const ON_HIT: Hook = Hook {
    function: "on_hit",
    parameters: 0,
};
/// Called for a unit that has just hit another one.
const ON_STRIKE: Hook = Hook {
    function: "on_strike",
    parameters: 0,
};

/// A function a script can have, that the game calls.
struct Hook {
    function: &'static str,
    parameters: usize,
}

/// A script of a mod.
#[derive(Debug, Clone)]
pub struct ModificationScript {
    path: PathBuf,
    script: AST,
}

impl ModificationScript {
    /// Compiles the scripts of the mods, in the order of the mods.
    ///
    /// # Errors
    /// Fails when a script is unreadable or not valid.
    pub fn compile_all(
        engine: &ScriptEngine,
        modifications: &[Modification],
    ) -> Result<Vec<Self>, ScriptError> {
        let mut scripts = Vec::new();
        for modification in modifications {
            for path in modification.scripts()? {
                let text = match fs::read_to_string(&path) {
                    Ok(text) => text,
                    Err(source) => return Err(ScriptError::Unreadable { path, source }),
                };
                scripts.push(Self::compile(engine, &text, path)?);
            }
        }
        Ok(scripts)
    }

    /// Compiles the text of a script.
    ///
    /// # Errors
    /// Fails when the text is not valid.
    pub fn compile(engine: &ScriptEngine, text: &str, path: PathBuf) -> Result<Self, ScriptError> {
        match engine.engine.compile(text) {
            Ok(script) => Ok(Self { path, script }),
            Err(source) => Err(ScriptError::InvalidScript { path, source }),
        }
    }

    pub(crate) fn on_start(&self, engine: &ScriptEngine, unit: &mut UnitScope) -> Result<(), ScriptError> {
        self.call(engine, unit, &ON_START, ())
    }

    pub(crate) fn on_tick(&self, engine: &ScriptEngine, unit: &mut UnitScope) -> Result<(), ScriptError> {
        self.call(engine, unit, &ON_TICK, ())
    }

    pub(crate) fn on_hit(&self, engine: &ScriptEngine, unit: &mut UnitScope) -> Result<(), ScriptError> {
        self.call(engine, unit, &ON_HIT, ())
    }

    pub(crate) fn on_strike(&self, engine: &ScriptEngine, unit: &mut UnitScope) -> Result<(), ScriptError> {
        self.call(engine, unit, &ON_STRIKE, ())
    }

    pub(crate) fn on_action(
        &self,
        engine: &ScriptEngine,
        unit: &mut UnitScope,
        action: ImmutableString,
    ) -> Result<(), ScriptError> {
        self.call(engine, unit, &ON_ACTION, (action,))
    }

    fn call(
        &self,
        engine: &ScriptEngine,
        unit: &mut UnitScope,
        hook: &Hook,
        arguments: impl FuncArgs,
    ) -> Result<(), ScriptError> {
        let exists = self
            .script
            .iter_functions()
            .any(|function| function.name == hook.function && function.params.len() == hook.parameters);
        if !exists {
            return Ok(());
        }
        let mut this = Dynamic::from(ScriptUnit::new(unit));
        let options = CallFnOptions::new().eval_ast(false).bind_this_ptr(&mut this);
        engine
            .engine
            .call_fn_with_options::<Dynamic>(
                options,
                &mut Scope::new(),
                &self.script,
                hook.function,
                arguments,
            )
            .map(drop)
            .map_err(|source| ScriptError::Hook {
                path: self.path.clone(),
                function: hook.function,
                source,
            })?;
        if let Some(changed) = this.try_cast::<ScriptUnit>() {
            *unit.unit_mut() = changed.state;
            *unit.memory_mut() = changed.memory;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit::UnitState;

    fn script(engine: &ScriptEngine, text: &str) -> ModificationScript {
        ModificationScript::compile(engine, text, "test.rhai".into()).expect("a valid script")
    }

    fn unit(engine: &ScriptEngine) -> UnitScope {
        UnitScope::new(engine, UnitState::default(), Dynamic::UNIT, Dynamic::UNIT)
    }

    #[test]
    fn a_script_changes_the_unit_and_remembers() {
        let engine = ScriptEngine::new();
        let script = script(
            &engine,
            "fn on_start() { this.memory.count = 1; } fn on_tick() { this.memory.count += 2; this.speed = this.memory.count; }",
        );
        let mut unit = unit(&engine);
        script.on_start(&engine, &mut unit).expect("a script that works");
        script.on_tick(&engine, &mut unit).expect("a script that works");
        assert_eq!(unit.unit().speed, 3.0);
    }

    #[test]
    fn a_script_without_function_does_nothing() {
        let engine = ScriptEngine::new();
        let mut unit = unit(&engine);
        let result = script(&engine, "fn other() {}").on_tick(&engine, &mut unit);
        assert!(result.is_ok());
        assert_eq!(unit.unit(), &UnitState::default());
    }

    #[test]
    fn a_script_that_never_ends_is_stopped() {
        let engine = ScriptEngine::new();
        let result = script(&engine, "fn on_tick() { loop {} }").on_tick(&engine, &mut unit(&engine));
        assert!(matches!(
            result,
            Err(ScriptError::Hook {
                function: "on_tick",
                ..
            })
        ));
    }
}
