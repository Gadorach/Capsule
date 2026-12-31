use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{JointAxis, JointLift, JointRest, TurnOrigin};

const USUAL_KEPT_TURN: f32 = 0.9;
const WHOLE_TURN: f32 = 1.0;

/// A joint that turns to the target of its unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AimedJoint {
    /// Joint that turns.
    pub joint: usize,
    /// Joint whose directions the turns are measured from.
    pub holder: usize,
    /// Lowest and highest turns to the left, in degrees.
    #[serde(default)]
    pub yaw: [f32; 2],
    /// Lowest and highest tilts downwards, in degrees.
    #[serde(default)]
    pub pitch: [f32; 2],
    /// Share of the way that is left covered in a tick, from 0 to 1.
    #[serde(default = "whole_turn")]
    pub speed: f32,
    /// Largest turn in a tick, in degrees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub largest_turn: Option<f32>,
    /// Share of its turn it keeps at each tick when nothing uses it.
    #[serde(default = "usual_kept_turn")]
    pub kept_turn: f32,
    /// The same share in some of the stances where the joints stay where they are, by stance.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub kept_in: BTreeMap<String, f32>,
    /// Joint that turns instead while the unit plays the clips of its other side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirrored: Option<usize>,
    /// Axis it turns to the left around.
    #[serde(default = "usual_upright_axis")]
    pub upright_axis: JointAxis,
    /// Axis it tilts downwards around.
    #[serde(default = "usual_tilt_axis")]
    pub tilt_axis: JointAxis,
    /// What its turn is measured from.
    #[serde(default)]
    pub measured_from: TurnOrigin,
    /// Axis of the holder that points ahead, for a turn measured from the holder.
    #[serde(default = "usual_ahead_axis")]
    pub ahead_axis: JointAxis,
    /// Whether its tilt goes the whole way over its back, its turn to the left being what is left then.
    #[serde(default)]
    pub turns_over: bool,
    /// Whether the gun counts as aimed without waiting for this joint.
    #[serde(default)]
    pub is_secondary: bool,
    /// Farthest target it turns to, in degrees to a side, or nothing when it turns as far as it can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<f32>,
    /// Whether a hit puts it back at once.
    #[serde(default = "usually")]
    pub is_reset: bool,
    /// Whether it starts from where it last aimed when its gun is used again, wherever it is by then.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_remembered: bool,
    /// How it is lifted, instead of pointing at the target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lift: Option<JointLift>,
    /// Where it goes when nothing uses it, besides the turn it loses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<JointRest>,
    /// Joints that turn when this one does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub followers: Vec<usize>,
    /// Share of its turn that they make.
    #[serde(default = "whole_turn")]
    pub followers_share: f32,
}

impl AimedJoint {
    /// The joint that turns instead of this one on the other side, if any.
    #[must_use]
    pub fn on_other_side(&self) -> Option<Self> {
        Some(Self {
            joint: self.mirrored?,
            upright_axis: self.upright_axis.mirrored(),
            tilt_axis: self.tilt_axis.mirrored(),
            mirrored: Some(self.joint),
            ..self.clone()
        })
    }
}

const fn whole_turn() -> f32 {
    WHOLE_TURN
}

const fn usually() -> bool {
    true
}

fn usual_kept_turn() -> f32 {
    USUAL_KEPT_TURN
}

const fn usual_upright_axis() -> JointAxis {
    JointAxis::Y
}

const fn usual_tilt_axis() -> JointAxis {
    JointAxis::X
}

const fn usual_ahead_axis() -> JointAxis {
    JointAxis::Z
}
