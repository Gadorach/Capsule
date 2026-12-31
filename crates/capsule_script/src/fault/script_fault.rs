use rhai::{EvalAltResult, ParseError, Position};

use super::FaultStep;

/// What the name of a function that has none begins with.
const UNNAMED: &str = "anon$";

/// Why a script does not run, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptFault {
    /// What is wrong.
    pub message: String,
    /// The functions it was in, from the one the game has called to the one that fails.
    pub steps: Vec<FaultStep>,
}

impl ScriptFault {
    /// Tells why a text is not a script.
    #[must_use]
    pub fn of_text(error: &ParseError) -> Self {
        let position = error.position();
        Self {
            message: message(&error.to_string(), position),
            steps: step(None, position).into_iter().collect(),
        }
    }

    /// Tells why a function the game has called fails.
    #[must_use]
    pub fn of_run(function: &str, error: &EvalAltResult) -> Self {
        let mut steps = Vec::new();
        let mut function = Some(function);
        let mut cause = error;
        while let EvalAltResult::ErrorInFunctionCall(called, _, inner, position) = cause {
            steps.extend(step(function, *position));
            function = Some(called.as_str()).filter(|name| !name.starts_with(UNNAMED));
            cause = inner;
        }
        steps.extend(step(function, cause.position()));
        Self {
            message: message(&cause.to_string(), cause.position()),
            steps,
        }
    }

    /// Where the script fails.
    #[must_use]
    pub fn place(&self) -> Option<&FaultStep> {
        self.steps.last()
    }
}

fn step(function: Option<&str>, position: Position) -> Option<FaultStep> {
    Some(FaultStep {
        function: function.map(str::to_owned),
        line: position.line()?.saturating_sub(1),
        column: position.position().map_or(0, |column| column.saturating_sub(1)),
    })
}

/// What an error says without its position, which is told apart.
fn message(text: &str, position: Position) -> String {
    let place = format!(" ({position})");
    text.strip_suffix(&place).unwrap_or(text).to_owned()
}

#[cfg(test)]
mod tests {
    use rhai::Scope;

    use super::*;
    use crate::engine::portable_engine;

    fn fault(script: &str) -> ScriptFault {
        let engine = portable_engine();
        let script = engine.compile(script).expect("a valid script");
        let result = engine.call_fn::<()>(&mut Scope::new(), &script, "start", ());
        ScriptFault::of_run("start", &result.expect_err("a script that fails"))
    }

    fn at(function: Option<&str>, line: usize, column: usize) -> FaultStep {
        FaultStep {
            function: function.map(str::to_owned),
            line,
            column,
        }
    }

    #[test]
    fn a_failure_goes_from_function_to_function() {
        let fault = fault("fn start() {\n    half(3);\n}\nfn half(number) {\n  number.missing;\n}");
        let steps = [at(Some("start"), 1, 4), at(Some("half"), 4, 9)];
        assert_eq!(fault.steps, steps);
        assert_eq!(fault.place(), Some(&steps[1]));
        assert!(!fault.message.contains("line"), "{}", fault.message);
    }

    #[test]
    fn a_function_without_any_name_has_none() {
        let fault = fault("fn start() {\n    [1].map(|one| one + ());\n}");
        assert_eq!(fault.place(), Some(&at(None, 1, 22)));
    }

    #[test]
    fn a_text_that_is_no_script_tells_where() {
        let error = portable_engine().compile("fn start() {\n    let = 3;\n}");
        let fault = ScriptFault::of_text(&error.expect_err("a text that is no script"));
        assert_eq!(fault.steps, [at(None, 1, 8)]);
        assert!(!fault.message.contains("line"), "{}", fault.message);
    }
}
