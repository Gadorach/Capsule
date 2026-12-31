use serde::Deserialize;

use crate::asset::AssetReference;

/// What the disc keeps in no table about the lobbed objects.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LobbedBindings {
    /// Scene with the pieces that every borg can throw.
    pub scene: AssetReference,
    /// Ticks before an object disappears.
    pub lifetime: u32,
    /// How an object turns in each tick around its own axes, in degrees.
    pub spin: [f32; 3],
    /// Joint whose axes are raised to throw an object.
    pub root_joint: usize,
    /// Greatest angle an object is thrown at, in degrees.
    pub greatest_angle: f32,
}
