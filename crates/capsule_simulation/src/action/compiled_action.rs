use std::fmt::{self, Formatter};

use capsule_content::definition::action::{ActionDefinition, ActionLayer, Assignments, Motion};
use capsule_content::layer::DefinitionKey;
use rhai::{INT, ImmutableString};

use super::CompiledTransition;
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
    pub(crate) transitions: Vec<CompiledTransition>,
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
        rules: &[CompiledTransition],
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
        transitions.extend(rules.iter().cloned());
        CompiledTransition::sort(&mut transitions);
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
            legs: Vec::new(),
            stops_legs: Vec::new(),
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
