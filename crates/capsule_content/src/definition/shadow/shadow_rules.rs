use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ShadowShape;
use crate::asset::AssetReference;

/// How the shadows of the units look.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShadowRules {
    /// Picture with their shapes, or nothing when there are no shadows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<AssetReference>,
    /// Share of the light a shadow hides when what casts it touches the floor.
    pub opacity: f32,
    /// Height above the floor from which nothing is left of it, for a unit of the usual size.
    pub height: f32,
    /// Distance above the floor it lies at, for a unit of the usual size.
    pub lift: f32,
    /// What the shadows look like, by the name the borgs use.
    pub shapes: BTreeMap<String, ShadowShape>,
}
