use capsule_content::definition::action::Assignments;
use capsule_content::definition::condition::{ConditionDefinition, ConditionStacking};
use capsule_content::layer::DefinitionKey;

use crate::script::{
    AssignmentList, AssignmentSource, AssignmentSubject, Expression, ScriptEngine, ScriptError,
};

/// Something that lasts on a unit, ready to run.
#[derive(Debug, Clone)]
pub(super) struct CompiledCondition {
    /// Ticks it lasts.
    pub(super) ticks: u32,
    /// Ticks it lasts at least when the unit receives it again, all of its ticks without any number.
    pub(super) renewed_ticks: Option<u32>,
    /// Whether a unit receives it.
    pub(super) when: Expression,
    /// Whether its time passes.
    pub(super) passes: Expression,
    pub(super) stacking: ConditionStacking,
    /// Whether it goes on when the unit turns into another borg.
    pub(super) outlives_forms: bool,
    pub(super) start: AssignmentList,
    pub(super) tick: AssignmentList,
    pub(super) end: AssignmentList,
}

impl CompiledCondition {
    /// Compiles the condition that the rules call `name`.
    pub(super) fn compile(
        engine: &ScriptEngine,
        rules: &DefinitionKey,
        name: &str,
        condition: &ConditionDefinition,
    ) -> Result<Self, ScriptError> {
        let part = format!("conditions.{name}");
        let source = AssignmentSource {
            definition: rules,
            part: &part,
            subject: AssignmentSubject::Unit,
        };
        let expression = |text: &str, field| engine.expression(text, source.place(field), source.subject);
        let assignments = |assignments: &Assignments, field: &str| {
            let part = format!("{part}.{field}");
            AssignmentList::compile(
                engine,
                &AssignmentSource {
                    part: &part,
                    ..source
                },
                assignments,
            )
        };
        Ok(Self {
            ticks: condition.ticks,
            renewed_ticks: condition.renewed_ticks,
            when: expression(&condition.when, "when")?,
            passes: expression(&condition.passes, "passes")?,
            stacking: condition.stacking,
            outlives_forms: condition.outlives_forms,
            start: assignments(&condition.start, "start")?,
            tick: assignments(&condition.tick, "tick")?,
            end: assignments(&condition.end, "end")?,
        })
    }
}
