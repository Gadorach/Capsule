use capsule_model::skeleton::hanging::ChainLink;
use serde::{Deserialize, Serialize};

use crate::definition::borg::combat::JointAxis;

/// A joint of a chain, which reaches from the end of the previous one to its own end.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChainLinkDefinition {
    /// The joint.
    pub joint: usize,
    /// Joint that decides where it hangs.
    pub holder: usize,
    /// Distance from its start to its end.
    pub length: f32,
    /// Place its end stays around, along the axes of its holder.
    pub centre: [f32; 3],
    /// Largest distance from that place to its end.
    pub reach: f32,
    /// What moves its end at each tick, along the axes of the root joint.
    pub push: [f32; 3],
    /// Direction, along the axes of its holder, that its own first axis stays the closest to.
    pub side: [f32; 3],
    /// The one of its own axes that goes from its start to its end.
    pub along: JointAxis,
}

impl From<&ChainLinkDefinition> for ChainLink {
    fn from(link: &ChainLinkDefinition) -> Self {
        Self {
            slot: link.joint,
            holder: link.holder,
            length: link.length,
            centre: link.centre.into(),
            reach: link.reach,
            push: link.push.into(),
            side: link.side.into(),
            along: link.along.direction().into(),
        }
    }
}
