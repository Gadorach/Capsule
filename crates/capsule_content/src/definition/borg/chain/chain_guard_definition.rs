use capsule_model::skeleton::hanging::ChainGuard;
use serde::{Deserialize, Serialize};

/// Something of the body that the ends of the joints of a chain stay out of.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ChainGuardDefinition {
    /// A ball around a place given along the axes of a joint.
    Ball {
        /// The joint.
        joint: usize,
        /// Place of its middle.
        centre: [f32; 3],
        /// Its radius.
        radius: f32,
    },
    /// A flat wall through a joint, only one side of which is free.
    Wall {
        /// The joint.
        joint: usize,
        /// Direction of the free side, along the axes of the joint.
        facing: [f32; 3],
    },
}

impl From<&ChainGuardDefinition> for ChainGuard {
    fn from(guard: &ChainGuardDefinition) -> Self {
        match *guard {
            ChainGuardDefinition::Ball {
                joint,
                centre,
                radius,
            } => Self::Ball {
                slot: joint,
                centre: centre.into(),
                radius,
            },
            ChainGuardDefinition::Wall { joint, facing } => Self::Wall {
                slot: joint,
                facing: facing.into(),
            },
        }
    }
}
