use serde::{Deserialize, Serialize};

use super::{JetFlame, JetFlicker};

/// A jet of a body or of a projectile, whose flames are seen while it is lit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JetDefinition {
    /// Number the sequences light it and put it out with.
    pub number: u32,
    /// Its flames.
    #[serde(default)]
    pub flames: Vec<JetFlame>,
    /// How the size of its flames changes.
    pub flicker: JetFlicker,
    /// Greatest angle its flames turn by in a tick, in degrees.
    pub turn_rate: f32,
}
