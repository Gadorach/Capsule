use std::fmt::{self, Debug, Formatter};

use capsule_script::run::RepeatedScript;
use rhai::{Dynamic, ImmutableString};

use super::{ScriptEngine, ScriptError, ScriptPlace, UnitScope};

const BOOLEAN: &str = "true or false";
const NAME: &str = "a name";

/// A compiled expression.
///
/// Only its place is written, since the compiled script has numbers that are not the same each time the game runs.
#[derive(Clone)]
pub(crate) struct Expression {
    pub(super) script: RepeatedScript,
    pub(super) place: ScriptPlace,
}

impl Debug for Expression {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("Expression").field(&self.place).finish()
    }
}

impl Expression {
    /// Computes the value for a unit.
    pub(crate) fn evaluate(
        &self,
        engine: &ScriptEngine,
        unit: &mut UnitScope,
    ) -> Result<Dynamic, ScriptError> {
        unit.evaluate(engine, &self.script)
            .map_err(|source| ScriptError::Evaluation {
                place: self.place.clone(),
                source,
            })
    }

    /// Whether a condition is true for a unit.
    pub(crate) fn is_true(&self, engine: &ScriptEngine, unit: &mut UnitScope) -> Result<bool, ScriptError> {
        let value = self.evaluate(engine, unit)?;
        value.as_bool().map_err(|actual| self.wrong_type(BOOLEAN, actual))
    }

    /// The name an expression gives for a unit.
    pub(crate) fn name(
        &self,
        engine: &ScriptEngine,
        unit: &mut UnitScope,
    ) -> Result<ImmutableString, ScriptError> {
        let value = self.evaluate(engine, unit)?;
        value
            .into_immutable_string()
            .map_err(|actual| self.wrong_type(NAME, actual))
    }

    /// The error of a value that is not `expected`.
    pub(super) fn wrong_type(&self, expected: &'static str, actual: &str) -> ScriptError {
        ScriptError::WrongType {
            place: self.place.clone(),
            expected,
            actual: actual.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::DefinitionKind;
    use capsule_content::layer::DefinitionKey;

    use super::*;
    use crate::script::AssignmentSubject;

    #[test]
    fn only_the_place_of_an_expression_is_written() {
        let place = ScriptPlace {
            definition: DefinitionKey {
                kind: DefinitionKind::Routine,
                id: "test".parse().expect("a valid name"),
            },
            field: "tick.count".to_owned(),
        };
        let engine = ScriptEngine::new();
        let text = "borg.parts.keys().len()";
        let expression = engine.expression(text, place.clone(), AssignmentSubject::Unit);
        let written = format!("{:?}", expression.expect("a valid expression"));
        assert_eq!(written, format!("Expression({place:?})"));
    }
}
