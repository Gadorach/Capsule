use capsule_model::skeleton::hanging::{ChainGuard, ChainLink, HangingChain};
use serde::{Deserialize, Serialize};

use super::{ChainGuardDefinition, ChainLinkDefinition};

/// Joints of the body that hang one from another and swing as the borg moves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChainDefinition {
    /// The joints, from the one the body holds to the last one.
    pub links: Vec<ChainLinkDefinition>,
    /// Share of the movement of the unit that they make at once.
    pub follow_share: f32,
    /// The same share while the unit rises in the air, when it is another one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rising_share: Option<f32>,
    /// Height above the ground that they keep, or nothing when the ground does not stop them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearance: Option<f32>,
    /// What they stay out of.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guards: Vec<ChainGuardDefinition>,
}

impl From<&ChainDefinition> for HangingChain {
    fn from(chain: &ChainDefinition) -> Self {
        Self {
            links: chain.links.iter().map(ChainLink::from).collect(),
            follow_share: chain.follow_share,
            rising_share: chain.rising_share,
            clearance: chain.clearance,
            guards: chain.guards.iter().map(ChainGuard::from).collect(),
        }
    }
}
