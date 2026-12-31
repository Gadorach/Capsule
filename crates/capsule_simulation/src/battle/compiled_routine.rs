use capsule_content::definition::action::Assignments;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{DefinitionKind, RoutineDefinition};
use capsule_content::layer::DefinitionKey;

use crate::script::{AssignmentList, AssignmentSource, AssignmentSubject, ScriptEngine, ScriptError};

/// Something a borg does all the time besides its actions, ready to run.
#[derive(Debug)]
pub(super) struct CompiledRoutine {
    /// What changes for a unit that gets the borg.
    pub(super) start: AssignmentList,
    /// What changes at every tick.
    pub(super) tick: AssignmentList,
}

impl CompiledRoutine {
    /// Compiles a routine.
    pub(super) fn compile(
        engine: &ScriptEngine,
        id: &DefinitionId,
        routine: &RoutineDefinition,
    ) -> Result<Self, ScriptError> {
        let key = DefinitionKey {
            kind: DefinitionKind::Routine,
            id: id.clone(),
        };
        let assignments = |assignments: &Assignments, part| {
            let source = AssignmentSource {
                definition: &key,
                part,
                subject: AssignmentSubject::Unit,
            };
            AssignmentList::compile(engine, &source, assignments)
        };
        Ok(Self {
            start: assignments(&routine.start, "start")?,
            tick: assignments(&routine.tick, "tick")?,
        })
    }
}
