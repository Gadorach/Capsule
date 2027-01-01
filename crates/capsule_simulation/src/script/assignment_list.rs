use capsule_content::definition::action::Assignments;

use super::assignment::Assignment;
use super::{AssignmentSource, ScriptEngine, ScriptError, UnitScope};

/// Assignments made one after the other.
#[derive(Debug, Clone, Default)]
pub(crate) struct AssignmentList(pub(super) Vec<Assignment>);

impl AssignmentList {
    /// Compiles the assignments of a part of a definition.
    pub(crate) fn compile(
        engine: &ScriptEngine,
        source: &AssignmentSource,
        assignments: &Assignments,
    ) -> Result<Self, ScriptError> {
        assignments
            .0
            .iter()
            .map(|(target, text)| Assignment::compile(engine, source, target, text))
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// Changes a unit.
    pub(crate) fn apply(&self, engine: &ScriptEngine, unit: &mut UnitScope) -> Result<(), ScriptError> {
        self.0
            .iter()
            .try_for_each(|assignment| assignment.apply(engine, unit))
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::DefinitionKind;
    use capsule_content::layer::DefinitionKey;
    use rhai::{Dynamic, Map};

    use super::*;
    use crate::script::AssignmentSubject;
    use crate::unit::UnitState;

    fn compile(engine: &ScriptEngine, assignments: &[(&str, &str)]) -> Result<AssignmentList, ScriptError> {
        let assignments = assignments
            .iter()
            .map(|&(target, text)| (target.to_owned(), text.to_owned()));
        let key = DefinitionKey {
            kind: DefinitionKind::Action,
            id: "test".parse().expect("a valid name"),
        };
        let source = AssignmentSource {
            definition: &key,
            part: "enter",
            subject: AssignmentSubject::Unit,
        };
        AssignmentList::compile(engine, &source, &Assignments(assignments.collect()))
    }

    fn run(assignments: &[(&str, &str)]) -> Result<UnitScope, ScriptError> {
        let engine = ScriptEngine::new();
        let borg = Map::from([("weight".into(), Dynamic::from_int(4))]);
        let mut unit = UnitScope::new(&engine, UnitState::default(), borg.into(), Dynamic::UNIT);
        compile(&engine, assignments)?.apply(&engine, &mut unit)?;
        Ok(unit)
    }

    #[test]
    fn each_assignment_sees_the_previous_ones() {
        let assignments = [
            ("memory.half", "borg.weight / 2"),
            ("gravity", "-1"),
            (
                "vertical_speed",
                "let speed = memory.half * 3; speed - unit.gravity",
            ),
        ];
        let unit = run(&assignments).expect("valid assignments");
        assert_eq!(unit.unit().vertical_speed, 7.0);
    }

    #[test]
    fn mistakes_are_found_when_compiling() {
        let engine = ScriptEngine::new();
        for target in ["sped", "grounded", "borg.weight", "memory."] {
            let error = compile(&engine, &[(target, "1")]).expect_err("an unknown target");
            assert!(matches!(error, ScriptError::UnknownTarget { .. }), "{target}");
        }
        for text in ["1 +", "unti.speed"] {
            let error = compile(&engine, &[("speed", text)]).expect_err("an invalid text");
            assert!(matches!(error, ScriptError::InvalidExpression { .. }), "{text}");
        }
    }

    #[test]
    fn mistakes_are_found_when_running() {
        for text in ["borg.wieght", "unit = 3", "unit.speed = 3"] {
            let error = run(&[("speed", text)]).expect_err("a failure");
            assert!(matches!(error, ScriptError::Evaluation { .. }), "{text}");
        }
        let error = run(&[("speed", "true")]).expect_err("a failure");
        assert!(matches!(error, ScriptError::WrongType { .. }));
    }
}
