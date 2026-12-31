use capsule_model::skeleton::Limb;
use serde::{Deserialize, Serialize};

/// The joints of a leg of a borg.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LegDefinition {
    /// Joint of the thigh.
    pub thigh: usize,
    /// Joint of the knee.
    pub knee: usize,
    /// Joint of the foot.
    pub foot: usize,
}

impl LegDefinition {
    /// What bends so that the foot goes somewhere.
    #[must_use]
    pub const fn limb(&self) -> Limb {
        Limb {
            start: self.thigh,
            hinge: self.knee,
            end: self.foot,
        }
    }
}
