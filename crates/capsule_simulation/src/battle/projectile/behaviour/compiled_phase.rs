use capsule_content::definition::action::Assignments;
use capsule_content::definition::behaviour::{BehaviourPhase, EndCause};
use capsule_content::layer::DefinitionKey;

use crate::action::CompiledTransition;
use crate::script::{AssignmentList, AssignmentSource, AssignmentSubject, ScriptEngine, ScriptError};

/// Something a projectile does until a transition makes it do something else, ready to run.
#[derive(Debug, Clone)]
pub(super) struct CompiledPhase {
    /// What does not end the projectile.
    pub(super) endures: Vec<EndCause>,
    /// Whether it does not hear what its unit calls.
    pub(super) ignores_calls: bool,
    /// Whether what can pull the projectile does, or nothing for when it is not still.
    pub(super) is_pulled: Option<bool>,
    pub(super) enter: AssignmentList,
    pub(super) tick: AssignmentList,
    pub(super) leave: AssignmentList,
    /// Ways out, the ones to try first before the others.
    pub(super) transitions: Vec<CompiledTransition>,
}

impl CompiledPhase {
    /// Compiles the phase that a definition calls `name`.
    pub(super) fn compile(
        engine: &ScriptEngine,
        key: &DefinitionKey,
        name: &str,
        phase: &BehaviourPhase,
    ) -> Result<Self, ScriptError> {
        let part = |part: &str| format!("phases.{name}.{part}");
        let assignments = |assignments: &Assignments, name: &str| {
            let source = AssignmentSource {
                definition: key,
                part: &part(name),
                subject: AssignmentSubject::Projectile,
            };
            AssignmentList::compile(engine, &source, assignments)
        };
        let transitions = part("transitions");
        let source = AssignmentSource {
            definition: key,
            part: &transitions,
            subject: AssignmentSubject::Projectile,
        };
        let mut transitions: Vec<_> = phase
            .transitions
            .iter()
            .map(|(name, transition)| CompiledTransition::compile(engine, &source, name, transition))
            .collect::<Result<_, _>>()?;
        CompiledTransition::sort(&mut transitions);
        Ok(Self {
            endures: phase.endures.clone(),
            ignores_calls: phase.ignores_calls,
            is_pulled: phase.is_pulled,
            enter: assignments(&phase.enter, "enter")?,
            tick: assignments(&phase.tick, "tick")?,
            leave: assignments(&phase.leave, "leave")?,
            transitions,
        })
    }
}
