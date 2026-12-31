use std::sync::Arc;

use rhai::ImmutableString;

use crate::action::CompiledAction;
use crate::battle::BattleRules;
use crate::unit::UnitProfile;

/// An action, and the role it plays for the borg.
#[derive(Debug, Clone)]
pub(super) struct CastAction {
    /// Borg the unit turns into first.
    pub(super) form: Option<Arc<UnitProfile>>,
    pub(super) role: ImmutableString,
    pub(super) action: Arc<CompiledAction>,
}

impl CastAction {
    /// The action that plays a role for a borg, if it has one.
    pub(super) fn find(rules: &BattleRules, profile: &UnitProfile, role: &ImmutableString) -> Option<Self> {
        let id = profile.borg.actions.get(role.as_str())?;
        let action = rules.actions.get(id).cloned()?;
        Some(Self {
            form: None,
            role: role.clone(),
            action,
        })
    }
}
