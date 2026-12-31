use std::iter;

use rhai::{AST, CallFnOptions, Dynamic, Engine, EvalAltResult, FnArgsVec, Scope};

use super::RunState;

/// The functions of a script, which are called again and again.
#[derive(Debug, Clone)]
pub struct ScriptFunctions {
    script: AST,
    state: RunState,
}

impl ScriptFunctions {
    /// The functions of a script.
    #[must_use]
    pub fn new(engine: &Engine, script: AST) -> Self {
        let mut state = RunState::new(engine);
        state.global.lib.push(script.shared_lib().clone());
        Self { script, state }
    }

    /// Calls a function, `this` being what it can change.
    ///
    /// The engine always has to be the same one.
    ///
    /// # Errors
    /// Fails when there is no such function, or when it fails.
    pub fn call(
        &mut self,
        engine: &Engine,
        this: &mut Dynamic,
        function: &str,
        mut arguments: impl AsMut<[Dynamic]>,
    ) -> Result<Dynamic, Box<EvalAltResult>> {
        let arguments = arguments.as_mut();
        let scope = &mut Scope::new();
        if !self.script.statements().is_empty() {
            // The functions can read the constants that these statements make.
            let options = CallFnOptions::new().bind_this_ptr(this);
            let arguments = arguments.iter_mut().map(Dynamic::take);
            let arguments: Vec<_> = arguments.collect();
            return engine.call_fn_with_options(options, scope, &self.script, function, arguments);
        }
        let mut context = self.state.context(engine, scope);
        let (changes_this, is_method) = (true, true);
        let mut given: FnArgsVec<_> = iter::once(this).chain(arguments).collect();
        let value = context.call_fn_raw(function, changes_this, is_method, &mut given);
        value.or_else(|failure| match *failure {
            EvalAltResult::Exit(value, _) => Ok(value),
            EvalAltResult::ErrorInFunctionCall(name, _, cause, _) if name == function => Err(cause),
            _ => Err(failure),
        })
    }
}

#[cfg(test)]
mod tests {
    use rhai::Map;

    use super::*;
    use crate::engine::portable_engine;

    fn functions(engine: &Engine, text: &str) -> ScriptFunctions {
        ScriptFunctions::new(engine, engine.compile(text).expect("a valid script"))
    }

    fn counter() -> Dynamic {
        Map::from([("count".into(), Dynamic::from_int(0))]).into()
    }

    /// The count after a few calls of `update`.
    fn count(text: &str) -> Dynamic {
        let engine = portable_engine();
        let mut functions = functions(&engine, text);
        let mut this = counter();
        for _ in 0..3 {
            assert!(functions.call(&engine, &mut this, "update", []).is_ok());
        }
        this.as_map_ref().expect("a map")["count"].clone()
    }

    #[test]
    fn a_function_calls_the_others_and_remembers() {
        let count = count(
            "fn add(number) { this.count += number; }
            fn both(way) { way.call(1) + way.call(2) }
            fn update() { this.add(1); let base = 2; this.count += both(|number| number * base); }",
        );
        assert_eq!(count.as_int(), Ok(21));
    }

    #[test]
    fn a_function_reads_the_constants_of_the_script() {
        let count = count("const STEP = 4; fn update() { this.count += global::STEP; }");
        assert_eq!(count.as_int(), Ok(12));
    }

    #[test]
    fn a_function_that_leaves_early_works() {
        let count = count("fn update() { this.count += 1; if this.count > 1 { exit(5); } return 3; }");
        assert_eq!(count.as_int(), Ok(3));
    }

    #[test]
    fn a_function_is_given_what_it_needs() {
        let engine = portable_engine();
        let texts = [
            "fn update(step, times) { step += 1; this.count += step * times; }",
            "const MORE = 1; fn update(step, times) { this.count += (step + global::MORE) * times; }",
        ];
        for text in texts {
            let mut functions = functions(&engine, text);
            let mut this = counter();
            for _ in 0..3 {
                let given = [Dynamic::from_int(2), Dynamic::from_int(4)];
                assert!(functions.call(&engine, &mut this, "update", given).is_ok());
            }
            let count = this.as_map_ref().expect("a map")["count"].clone();
            assert_eq!(count.as_int(), Ok(36), "{text}");
        }
    }

    #[test]
    fn a_failure_is_the_one_of_the_engine() {
        let engine = portable_engine();
        let text = "fn deep() { throw \"no\"; } fn update() { deep(); } fn endless() { loop {} }";
        let mut functions = functions(&engine, text);
        for function in ["update", "endless"] {
            let options = CallFnOptions::new();
            let script = &functions.script;
            let expected =
                engine.call_fn_with_options::<Dynamic>(options, &mut Scope::new(), script, function, ());
            let actual = functions.call(&engine, &mut counter(), function, []);
            let expected = expected.expect_err("a function that fails").to_string();
            assert_eq!(actual.expect_err("a function that fails").to_string(), expected);
        }
        assert!(functions.call(&engine, &mut counter(), "missing", []).is_err());
    }

    #[test]
    fn each_call_has_the_right_to_as_many_operations() {
        let engine = portable_engine();
        let text = "fn update() { for number in 0..200000 { this.count += 1; } }";
        let mut functions = functions(&engine, text);
        for _ in 0..3 {
            assert!(functions.call(&engine, &mut counter(), "update", []).is_ok());
        }
    }
}
