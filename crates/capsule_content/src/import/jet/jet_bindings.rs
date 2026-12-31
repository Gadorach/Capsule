use serde::Deserialize;

use crate::asset::AssetReference;
use crate::definition::jet::JetFlicker;

/// What the disc keeps in no table about the jets.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JetBindings {
    /// Scene their flames are pieces of.
    pub scene: AssetReference,
    /// How the size of their flames changes.
    pub flicker: JetFlicker,
    /// Greatest angle their flames turn by in a tick, in degrees.
    pub turn_rate: f32,
}
