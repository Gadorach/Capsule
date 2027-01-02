use capsule_content::definition::action::Assignments;
use capsule_content::definition::behaviour::{BehaviourPhase, EndCause};
use capsule_content::layer::DefinitionKey;

use crate::action::CompiledTransition;
use crate::script::{AssignmentList, AssignmentSource, AssignmentSubject, ScriptEngine, ScriptError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stock {
    Shown,
    Keeper,
    Wire,
    ScatterFlight,
    ScatterShrink,
    GroundBlast,
    Swelling,
    HeldFlame,
    Flame,
    FloatingBomb,
    FallingBomb,
    WaitingRings,
}

impl Stock {
    fn of(key: &DefinitionKey, name: &str, phase: &BehaviourPhase) -> Option<Self> {
        use capsule_content::definition::behaviour::BehaviourDefinition;
        let (kind, text) = match (key.id.as_str(), name) {
            ("shown", "shows") => (
                Self::Shown,
                include_str!("../../../../../../content/definitions/behaviours/shown.toml"),
            ),
            ("kept_by_another", "stays") => (
                Self::Keeper,
                include_str!("../../../../../../content/definitions/behaviours/kept_by_another.toml"),
            ),
            ("laid_wire", "laid") => (
                Self::Wire,
                include_str!("../../../../../../content/definitions/behaviours/laid_wire.toml"),
            ),
            ("ground_blast", "rises") => (
                Self::GroundBlast,
                include_str!("../../../../../../content/definitions/behaviours/ground_blast.toml"),
            ),
            ("swelling", "swells") => (
                Self::Swelling,
                include_str!("../../../../../../content/definitions/behaviours/swelling.toml"),
            ),
            ("held_flame", "burns") => (
                Self::HeldFlame,
                include_str!("../../../../../../content/definitions/behaviours/held_flame.toml"),
            ),
            ("flame", "burns") => (
                Self::Flame,
                include_str!("../../../../../../content/definitions/behaviours/flame.toml"),
            ),
            ("floating_bomb", "waits") => (
                Self::FloatingBomb,
                include_str!("../../../../../../content/definitions/behaviours/floating_bomb.toml"),
            ),
            ("falling_bomb", "falls") => (
                Self::FallingBomb,
                include_str!("../../../../../../content/definitions/behaviours/falling_bomb.toml"),
            ),
            ("lifting_rings", "waits") => (
                Self::WaitingRings,
                include_str!("../../../../../../content/definitions/behaviours/lifting_rings.toml"),
            ),
            ("scattered_piece", "flies" | "shrinks") => (
                if name == "flies" {
                    Self::ScatterFlight
                } else {
                    Self::ScatterShrink
                },
                include_str!("../../../../../../content/definitions/behaviours/scattered_piece.toml"),
            ),
            _ => return None,
        };
        let original: BehaviourDefinition = toml::from_str(text).ok()?;
        (original.phases.get(name)? == phase).then_some(kind)
    }
}

#[cfg(test)]
#[test]
fn an_edited_wire_must_keep_the_surrounding_units() {
    use capsule_content::definition::{DefinitionKind, behaviour::BehaviourDefinition};
    let key = DefinitionKey {
        kind: DefinitionKind::Behaviour,
        id: "laid_wire".parse().unwrap(),
    };
    let mut wire: BehaviourDefinition = toml::from_str(include_str!(
        "../../../../../../content/definitions/behaviours/laid_wire.toml"
    ))
    .unwrap();
    let phase = wire.phases.get_mut("laid").unwrap();
    assert_eq!(Stock::of(&key, "laid", phase), Some(Stock::Wire));
    phase
        .tick
        .0
        .push(("own.others".into(), "projectile.units".into()));
    assert_eq!(Stock::of(&key, "laid", phase), None);
}

/// Something a projectile does until a transition makes it do something else, ready to run.
#[derive(Debug, Clone)]
pub(super) struct CompiledPhase {
    pub(super) stock: Option<Stock>,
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
            stock: Stock::of(key, name, phase),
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
