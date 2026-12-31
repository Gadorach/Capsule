use std::collections::BTreeMap;

use serde::Deserialize;

use super::{EffectRecords, SprayBinding};
use crate::asset::AssetReference;
use crate::definition::common::DefinitionId;

/// How the tables of the disc become effects.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectBindings {
    /// Scene their pieces are in, unless they are in the file of the unit that makes them.
    pub scene: AssetReference,
    /// Where each effect comes from.
    pub from: BTreeMap<DefinitionId, EffectBinding>,
}

/// Where the pieces of an effect come from.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EffectBinding {
    /// Whether they are in the file of the unit that makes it.
    pub is_own: bool,
    /// Those that swell and fade.
    pub pieces: Vec<EffectRecords>,
    /// Those it throws around.
    pub sprays: Vec<SprayBinding>,
}
