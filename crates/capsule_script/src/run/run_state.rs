use rhai::{Caches, Dynamic, Engine, EvalAltResult, EvalContext, Expression, GlobalRuntimeState, Scope};

use super::RepeatedScript;

/// What an engine keeps from one script to the next.
///
/// It looks only once for each function the scripts call, which takes longer than most expressions.
#[derive(Debug, Clone)]
pub struct RunState {
    pub(super) global: GlobalRuntimeState,
    caches: Caches,
}

impl RunState {
    /// The state of an engine that has run nothing yet.
    #[must_use]
    pub fn new(engine: &Engine) -> Self {
        let mut caches = Caches::new();
        // Without it, each script would make one and take it away.
        caches.push_fn_resolution_cache();
        Self {
            global: engine.new_global_runtime_state(),
            caches,
        }
    }

    /// Runs a script and gives its value, its own variables leaving the scope at the end.
    ///
    /// The value is the one the engine gives without this state, which always has to be used with the same engine.
    ///
    /// # Errors
    /// Fails when the script does.
    pub fn run(
        &mut self,
        engine: &Engine,
        scope: &mut Scope,
        script: &RepeatedScript,
    ) -> Result<Dynamic, Box<EvalAltResult>> {
        let size = scope.len();
        let value = match &script.tree {
            Some(tree) => {
                let tree = Expression::from(tree);
                let value = self.context(engine, scope).eval_expression_tree(&tree);
                value.map(Dynamic::flatten).or_else(returned)
            }
            None => engine.eval_ast_with_scope(scope, &script.script),
        };
        scope.rewind(size);
        value
    }

    /// Where a script runs, as if it was the first one.
    pub(super) fn context<'a, 'scope>(
        &'a mut self,
        engine: &'a Engine,
        scope: &'a mut Scope<'scope>,
    ) -> EvalContext<'a, 'a, 'scope, 'a, 'a, 'a> {
        // Each script has the right to as many operations.
        self.global.num_operations = 0;
        self.global.always_search_scope = false;
        EvalContext::new(engine, &mut self.global, &mut self.caches, scope, None)
    }
}

/// The value of a script that stops before its end, which the engine takes for a failure.
fn returned(failure: Box<EvalAltResult>) -> Result<Dynamic, Box<EvalAltResult>> {
    match *failure {
        EvalAltResult::Return(value, _) | EvalAltResult::Exit(value, _) => Ok(value),
        _ => Err(failure),
    }
}

#[cfg(test)]
mod tests {
    use rhai::INT;

    use super::*;
    use crate::engine::portable_engine;

    /// Scripts of every form an expression can have, `unit` and `memory` being in the scope.
    const SCRIPTS: [&str; 14] = [
        "",
        "7",
        "unit.speed",
        "unit.speed * 2.5 + memory.count",
        "max(unit.speed, 3.0)",
        "if unit.speed > 1.0 { \"runs\" } else { \"walks\" }",
        "let twice = unit.speed * 2.0; let more = twice + 1.0; more",
        "const LIMIT = 4; if memory.count > LIMIT { return \"over\"; } memory.count",
        "if memory.count == 5 { exit(\"left\") } else { 0 }",
        "let sum = 0; for number in 0..memory.count { if number == 3 { break; } sum += number; } sum",
        "let names = [\"near\", \"shot\"]; names.map(|name| name.len() * memory.count)",
        "let outer = memory.count; eval(\"let made = 4; made\") + outer",
        "memory.count += 1; memory.count",
        "[unit.speed, #{ count: memory.count, name: `is ${memory.count}` }]",
    ];

    fn scope() -> Scope<'static> {
        let mut scope = Scope::new();
        let unit = rhai::Map::from([("speed".into(), Dynamic::from_float(1.5))]);
        let memory = rhai::Map::from([("count".into(), Dynamic::from_int(5))]);
        scope.push_constant("unit", unit).push("memory", memory);
        scope
    }

    fn script(engine: &Engine, text: &str) -> RepeatedScript {
        let script = engine.compile_with_scope(&scope(), text);
        RepeatedScript::new(script.expect("a valid script"))
    }

    #[test]
    fn the_values_are_those_of_the_engine() {
        let engine = portable_engine();
        let mut state = RunState::new(&engine);
        let (mut expected, mut actual) = (scope(), scope());
        for _ in 0..3 {
            for text in SCRIPTS {
                let script = script(&engine, text);
                let value: Dynamic = engine
                    .eval_ast_with_scope(&mut expected, &script.script)
                    .expect("a script that works");
                expected.rewind(actual.len());
                let kept = state
                    .run(&engine, &mut actual, &script)
                    .expect("a script that works");
                assert_eq!(format!("{kept:?}"), format!("{value:?}"), "{text}");
                assert_eq!(format!("{actual:?}"), format!("{expected:?}"), "{text}");
            }
        }
    }

    #[test]
    fn each_script_has_the_right_to_as_many_operations() {
        let engine = portable_engine();
        let mut state = RunState::new(&engine);
        let long = script(&engine, "let sum = 0; for number in 0..200000 { sum += 1; } sum");
        for _ in 0..3 {
            let sum = state
                .run(&engine, &mut scope(), &long)
                .expect("a script that ends");
            assert_eq!(sum.as_int(), Ok(200_000));
        }
        let endless = script(&engine, "loop {}");
        assert!(state.run(&engine, &mut scope(), &endless).is_err());
    }

    #[test]
    fn a_script_that_fails_changes_nothing_for_the_next_ones() {
        let engine = portable_engine();
        let mut state = RunState::new(&engine);
        let mut scope = scope();
        let failing = script(&engine, "let extra = 1; { let more = 2; throw \"no\"; }");
        let size = scope.len();
        assert!(state.run(&engine, &mut scope, &failing).is_err());
        assert_eq!(scope.len(), size);
        let working = script(&engine, "let extra = memory.count; extra + 1");
        let value = state
            .run(&engine, &mut scope, &working)
            .expect("a script that works");
        assert_eq!(value.as_int(), Ok(6 as INT));
    }
}
