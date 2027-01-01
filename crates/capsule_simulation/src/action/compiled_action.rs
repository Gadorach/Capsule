use std::fmt::{self, Formatter};
use std::sync::Arc;

use capsule_content::definition::action::{ActionDefinition, ActionLayer, Assignments, Motion};
use capsule_content::layer::DefinitionKey;
use rhai::{INT, ImmutableString};

use super::CompiledTransition;
use super::compiled_transition::{Gate, RuleExits};
use crate::script::{
    AssignmentList, AssignmentSource, AssignmentSubject, Expression, ScriptEngine, ScriptError,
};

/// Stance of a unit that only plays a movement.
const STILL_STANCE: &str = "standing";

/// Something a unit does, ready to run.
///
/// It never changes, and only its name is written.
#[derive(Clone)]
pub(crate) struct CompiledAction {
    pub(crate) name: ImmutableString,
    pub(crate) clip: Option<ImmutableString>,
    pub(crate) layer: ActionLayer,
    pub(crate) stance: ImmutableString,
    pub(crate) motion: Motion,
    pub(crate) is_limited: bool,
    pub(crate) spends_push: bool,
    pub(crate) lands_in_pose: bool,
    /// When it goes on deciding while a hit holds the unit.
    pub(crate) goes_on_held: Option<Expression>,
    /// Ticks before these limits count.
    pub(crate) limited_after: INT,
    pub(crate) enter: AssignmentList,
    /// What changes as a tick begins, before its clip goes on.
    pub(crate) begin: AssignmentList,
    pub(crate) tick: AssignmentList,
    pub(crate) leave: AssignmentList,
    /// Ways out, the ones to try first before the others.
    transitions: Vec<CompiledTransition>,
    ends: Vec<CompiledTransition>,
    rules: Arc<RuleExits>,
    legs: Vec<String>,
    stops_legs: Vec<String>,
}

impl fmt::Debug for CompiledAction {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("CompiledAction").field(&self.name).finish()
    }
}

impl CompiledAction {
    /// Compiles an action, `rules` being the ways out the rules add.
    pub(super) fn compile(
        engine: &ScriptEngine,
        key: &DefinitionKey,
        action: &ActionDefinition,
        rules: Arc<RuleExits>,
    ) -> Result<Self, ScriptError> {
        let assignments = |assignments: &Assignments, part| {
            let source = AssignmentSource {
                definition: key,
                part,
                subject: AssignmentSubject::Unit,
            };
            AssignmentList::compile(engine, &source, assignments)
        };
        let source = AssignmentSource {
            definition: key,
            part: CompiledTransition::TABLE,
            subject: AssignmentSubject::Unit,
        };
        let mut transitions: Vec<_> = action
            .transitions
            .iter()
            .map(|(name, transition)| CompiledTransition::compile(engine, &source, name, transition))
            .collect::<Result<_, _>>()?;
        CompiledTransition::sort(&mut transitions);
        let (ends, transitions) = transitions.into_iter().partition(|t| t.is_end);
        let goes_on_held = action.goes_on_held.as_ref().map(|condition| {
            let source = AssignmentSource {
                definition: key,
                part: "goes_on_held",
                subject: AssignmentSubject::Unit,
            };
            engine.expression(condition, source.place("when"), source.subject)
        });
        Ok(Self {
            goes_on_held: goes_on_held.transpose()?,
            name: key.id.as_str().into(),
            clip: action.clip.as_ref().map(ImmutableString::from),
            layer: action.layer,
            stance: action.stance.as_str().into(),
            motion: action.motion,
            spends_push: action.spends_push,
            lands_in_pose: action.lands_in_pose,
            is_limited: action.is_limited,
            limited_after: action.limited_after.into(),
            enter: assignments(&action.enter, "enter")?,
            begin: assignments(&action.begin, "begin")?,
            tick: assignments(&action.tick, "tick")?,
            leave: assignments(&action.leave, "leave")?,
            transitions,
            ends,
            rules,
            legs: action.legs.clone(),
            stops_legs: action.stops_legs.clone(),
        })
    }

    /// What a unit does when it only plays the clip or the sequence of a name, from which nothing leads anywhere.
    pub(crate) fn show(name: &str) -> Self {
        Self {
            name: name.into(),
            clip: Some(name.into()),
            layer: ActionLayer::default(),
            stance: STILL_STANCE.into(),
            motion: Motion::default(),
            is_limited: false,
            spends_push: false,
            lands_in_pose: false,
            goes_on_held: None,
            limited_after: 0,
            enter: AssignmentList::default(),
            begin: AssignmentList::default(),
            tick: AssignmentList::default(),
            leave: AssignmentList::default(),
            transitions: Vec::new(),
            ends: Vec::new(),
            rules: Arc::default(),
            legs: Vec::new(),
            stops_legs: Vec::new(),
        }
    }

    pub(crate) fn exits<'a>(
        &'a self,
        stance: &str,
        is_end: bool,
    ) -> impl Iterator<Item = (&'a CompiledTransition, Gate)> + use<'a> {
        if is_end {
            self.rules.merge(&self.ends, None)
        } else {
            self.rules.merge(&self.transitions, Some(stance))
        }
    }

    /// Whether an action of the upper body goes on while the legs have a stance.
    pub(crate) fn goes_with(&self, stance: &str) -> bool {
        self.legs.is_empty() || self.legs.iter().any(|legs| legs == stance)
    }

    /// Whether the legs become free when an action of the upper body starts while they have a stance.
    pub(crate) fn frees_legs(&self, stance: &str) -> bool {
        !self.goes_with(stance) || self.stops_legs.iter().any(|legs| legs == stance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capsule_content::definition::{DefinitionKind, RuleTransition};
    use std::collections::BTreeMap;

    #[test]
    fn changing_stance_keeps_priority_ties_and_ends_separate() {
        let engine = ScriptEngine::new();
        let key = DefinitionKey {
            kind: DefinitionKind::Action,
            id: "test".parse().unwrap(),
        };
        let action = toml::from_str(
            r#"
            [transitions]
            first = { to = "local", priority = 1, when = "true" }
            second = { to = "last", priority = -1, when = "true" }
            done = { to = "end", is_end = true, when = "true" }
        "#,
        )
        .unwrap();
        let rules: BTreeMap<String, RuleTransition> = toml::from_str(
            r#"
            a = { to = "first", stances = ["standing", "air", "standing"], priority = 1, when = "true" }
            b = { to = "second", stances = ["standing"], priority = 1, when = "true" }
            c = { to = "urgent", stances = ["air"], priority = 2, when = "true", form = "unit.role" }
        "#,
        )
        .unwrap();
        let index = RuleExits::compile(&engine, &key, &rules).unwrap();
        let compiled = CompiledAction::compile(&engine, &key, &action, Arc::new(index)).unwrap();
        let names = |stance: &str, end| {
            compiled
                .exits(stance, end)
                .map(|(t, _)| t.to.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(names("standing", false), ["local", "first", "second", "last"]);
        assert_eq!(names("air", false), ["urgent", "local", "first", "last"]);
        assert_eq!(names("other", false), ["local", "last"]);
        assert_eq!(names("air", true), ["end"]);
        assert_eq!(CompiledAction::show("test").exits("air", false).count(), 0);
    }
}
