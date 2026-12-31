use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_content::definition::action::ActionDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{DefinitionKind, RuleTransition};
use capsule_content::layer::DefinitionKey;

use super::{CompiledAction, CompiledTransition};
use crate::script::{ScriptEngine, ScriptError};

/// Every action, compiled.
#[derive(Debug, Clone, Default)]
pub(crate) struct ActionLibrary {
    actions: BTreeMap<DefinitionId, Arc<CompiledAction>>,
}

impl ActionLibrary {
    /// Compiles actions, with the ways out that `rules` add to them.
    pub(crate) fn compile(
        engine: &ScriptEngine,
        actions: &BTreeMap<DefinitionId, ActionDefinition>,
        rules: (&DefinitionKey, &BTreeMap<String, RuleTransition>),
    ) -> Result<Self, ScriptError> {
        let (rules_key, transitions) = rules;
        let transitions = transitions
            .iter()
            .map(|(name, rule)| CompiledTransition::compile_rule(engine, rules_key, name, rule))
            .collect::<Result<Vec<_>, _>>()?;
        let actions = actions
            .iter()
            .map(|(id, action)| {
                let key = DefinitionKey {
                    kind: DefinitionKind::Action,
                    id: id.clone(),
                };
                let action = CompiledAction::compile(engine, &key, action, &transitions)?;
                Ok((id.clone(), Arc::new(action)))
            })
            .collect::<Result<_, ScriptError>>()?;
        Ok(Self { actions })
    }

    /// The action with a name.
    pub(crate) fn get(&self, id: &DefinitionId) -> Option<&Arc<CompiledAction>> {
        self.actions.get(id)
    }
}
