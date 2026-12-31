use std::cmp::Reverse;

use capsule_content::definition::RuleTransition;
use capsule_content::definition::action::TransitionDefinition;
use capsule_content::layer::DefinitionKey;
use rhai::ImmutableString;

use crate::script::{AssignmentSource, AssignmentSubject, Expression, ScriptEngine, ScriptError};

/// A way out of an action.
#[derive(Debug, Clone)]
pub(crate) struct CompiledTransition {
    /// Role of the next action.
    pub(crate) to: ImmutableString,
    /// Borg the unit turns into first.
    pub(crate) form: Option<Expression>,
    /// Condition.
    pub(crate) when: Expression,
    /// The highest is tried first.
    priority: i32,
    /// Whether it is how the action ends by itself.
    pub(crate) is_end: bool,
    /// Stances it is open from, or nothing when it always is.
    stances: Option<Vec<ImmutableString>>,
}

impl CompiledTransition {
    /// Table that holds them in the definitions.
    pub(super) const TABLE: &'static str = "transitions";

    /// Compiles the way out that a definition calls `name`.
    pub(crate) fn compile(
        engine: &ScriptEngine,
        source: &AssignmentSource,
        name: &str,
        transition: &TransitionDefinition,
    ) -> Result<Self, ScriptError> {
        let expression = |text: &str, part| {
            let place = source.place(&format!("{name}.{part}"));
            engine.expression(text, place, source.subject)
        };
        let form = transition.form.as_ref();
        Ok(Self {
            to: transition.to.as_str().into(),
            form: form.map(|form| expression(form, "form")).transpose()?,
            when: expression(&transition.when, "when")?,
            priority: transition.priority,
            is_end: transition.is_end,
            stances: None,
        })
    }

    /// Compiles the way out that the rules call `name`, which every action with one of its stances has.
    pub(super) fn compile_rule(
        engine: &ScriptEngine,
        key: &DefinitionKey,
        name: &str,
        rule: &RuleTransition,
    ) -> Result<Self, ScriptError> {
        let transition = TransitionDefinition {
            to: rule.to.clone(),
            form: rule.form.clone(),
            when: rule.when.clone(),
            priority: rule.priority,
            is_end: false,
        };
        let source = AssignmentSource {
            definition: key,
            part: Self::TABLE,
            subject: AssignmentSubject::Unit,
        };
        Ok(Self {
            stances: Some(rule.stances.iter().map(ImmutableString::from).collect()),
            ..Self::compile(engine, &source, name, &transition)?
        })
    }

    /// Whether it is open while the unit has a stance.
    pub(crate) fn is_open_from(&self, stance: &str) -> bool {
        let stances = self.stances.as_ref();
        stances.is_none_or(|stances| stances.iter().any(|open| open == stance))
    }

    /// Puts the ways out in the order to try them.
    pub(crate) fn sort(transitions: &mut [Self]) {
        transitions.sort_by_key(|transition| Reverse(transition.priority));
    }
}
