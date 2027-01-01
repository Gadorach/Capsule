use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::definition::RuleTransition;
use capsule_content::definition::action::TransitionDefinition;
use capsule_content::layer::DefinitionKey;
use rhai::ImmutableString;

use crate::script::{AssignmentSource, AssignmentSubject, Expression, ScriptEngine, ScriptError, UnitScope};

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

    /// Puts the ways out in the order to try them.
    pub(crate) fn sort(transitions: &mut [Self]) {
        transitions.sort_by_key(|transition| Reverse(transition.priority));
    }
}

/// Global transitions never end an action by themselves. Share one index
/// across actions, selecting the current stance each time (it can change).
#[derive(Default)]
pub(super) struct RuleExits(BTreeMap<ImmutableString, Vec<Arc<RuleExit>>>);

struct RuleExit {
    transition: CompiledTransition,
    gate: Gate,
}

#[derive(Clone, Copy)]
pub(crate) enum Gate {
    Always,
    Attack,
    Special,
    Jump,
    Exchange,
    Memory(&'static str),
    Spent,
}

impl Gate {
    fn for_condition(text: &str) -> Self {
        let text = text.trim();
        if text.contains("||") {
            return Self::Always;
        }
        match text.split(" && ").next().unwrap_or_default() {
            "input.attack_pressed" => Self::Attack,
            "input.special_pressed" => Self::Special,
            "input.jump" => Self::Jump,
            "memory.calls_special" => Self::Memory("calls_special"),
            "memory.releases_shot" => Self::Memory("releases_shot"),
            "memory.releases_special" => Self::Memory("releases_special"),
            "memory.power == 0.0" if text == "memory.power == 0.0 && borg.forms.contains(\"spent\")" => {
                Self::Spent
            }
            "rules.additions.borg_switch"
                if text.starts_with("rules.additions.borg_switch && input.exchange && ") =>
            {
                Self::Exchange
            }
            _ => Self::Always,
        }
    }

    /// Only reject a known false prerequisite. Missing or unexpected
    /// values must still go through the usual role lookup and script.
    pub(crate) fn blocked(
        self,
        scope: &UnitScope,
        borg: &capsule_content::definition::borg::BorgDefinition,
    ) -> bool {
        match self {
            Self::Always => false,
            Self::Attack => !scope.input().attack_pressed,
            Self::Special => !scope.input().special_pressed,
            Self::Jump => !scope.input().jump,
            Self::Exchange => !scope.input().exchange,
            Self::Memory(key) => scope.memory().get(key).is_some_and(|v| v.as_bool() == Ok(false)),
            Self::Spent => scope.memory().get("power").is_some_and(|v| {
                v.as_float()
                    .is_ok_and(|power| power.abs() > f32::EPSILON || !borg.forms.contains_key("spent"))
            }),
        }
    }
}

impl RuleExits {
    pub(super) fn compile(
        engine: &ScriptEngine,
        key: &DefinitionKey,
        rules: &BTreeMap<String, RuleTransition>,
    ) -> Result<Self, ScriptError> {
        let mut index = Self::default();
        for (name, rule) in rules {
            let exit = Arc::new(RuleExit {
                transition: CompiledTransition::compile_rule(engine, key, name, rule)?,
                gate: Gate::for_condition(&rule.when),
            });
            for stance in exit.transition.stances.iter().flatten() {
                let list = index.0.entry(stance.clone()).or_default();
                if !list.last().is_some_and(|last| Arc::ptr_eq(last, &exit)) {
                    list.push(exit.clone());
                }
            }
        }
        for list in index.0.values_mut() {
            list.sort_by_key(|exit| Reverse(exit.transition.priority));
        }
        Ok(index)
    }

    /// Merge the two sorted lists in the original stable order: local
    /// transitions win ties, followed by rules in definition key order.
    pub(super) fn merge<'a>(
        &'a self,
        mut local: &'a [CompiledTransition],
        stance: Option<&str>,
    ) -> impl Iterator<Item = (&'a CompiledTransition, Gate)> + use<'a> {
        let mut global = stance.and_then(|s| self.0.get(s)).map_or(&[][..], Vec::as_slice);
        std::iter::from_fn(move || {
            if let Some((rule, rest)) = global.split_first()
                && local
                    .first()
                    .is_none_or(|t| t.priority < rule.transition.priority)
            {
                global = rest;
                return Some((&rule.transition, rule.gate));
            }
            let (exit, rest) = local.split_first()?;
            local = rest;
            Some((exit, Gate::Always))
        })
    }
}
