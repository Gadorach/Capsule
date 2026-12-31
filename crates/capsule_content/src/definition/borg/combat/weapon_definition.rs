use serde::{Deserialize, Serialize};

/// What a borg does with one of its attack buttons.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponDefinition {
    /// Whether the button does something.
    pub is_usable: bool,
    /// Whether a unit that lands uses it at once, without waiting until it has recovered.
    #[serde(default)]
    pub cuts_landing: bool,
    /// What the weapon has to gather before its strong attack, when it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charge: Option<f32>,
}
