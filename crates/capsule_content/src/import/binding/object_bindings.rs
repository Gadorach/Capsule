use serde::Deserialize;

use crate::asset::AssetReference;

/// What the disc keeps in no table about the objects.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectBindings {
    /// Scene with the pieces that every borg can shoot.
    pub scene: AssetReference,
    /// Ticks before an object disappears.
    pub lifetime: u32,
    /// How an object turns in each tick around its own axes, in degrees.
    pub spin: [f32; 3],
}
