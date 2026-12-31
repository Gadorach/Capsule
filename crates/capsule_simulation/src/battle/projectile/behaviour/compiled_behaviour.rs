use std::collections::BTreeMap;

use capsule_content::definition::DefinitionKind;
use capsule_content::definition::behaviour::BehaviourDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::DefinitionKey;
use rhai::ImmutableString;

use super::CompiledPhase;
use crate::script::{ScriptEngine, ScriptError};

/// What a projectile does besides flying, ready to run.
#[derive(Debug, Clone)]
pub(in crate::battle) struct CompiledBehaviour {
    /// Phase it starts with.
    pub(super) first: ImmutableString,
    /// Whether its expressions see the units of the battle.
    pub(super) sees_units: bool,
    phases: BTreeMap<ImmutableString, CompiledPhase>,
}

impl CompiledBehaviour {
    /// Compiles a behaviour.
    pub(in crate::battle) fn compile(
        engine: &ScriptEngine,
        id: &DefinitionId,
        behaviour: &BehaviourDefinition,
    ) -> Result<Self, ScriptError> {
        let key = DefinitionKey {
            kind: DefinitionKind::Behaviour,
            id: id.clone(),
        };
        let phases = behaviour.phases.iter().map(|(name, phase)| {
            let phase = CompiledPhase::compile(engine, &key, name, phase)?;
            Ok((ImmutableString::from(name), phase))
        });
        Ok(Self {
            first: behaviour.first.as_str().into(),
            sees_units: behaviour.sees_units,
            phases: phases.collect::<Result<_, ScriptError>>()?,
        })
    }

    /// The phase with a name.
    pub(super) fn phase(&self, name: &str) -> Option<&CompiledPhase> {
        self.phases.get(name)
    }
}
