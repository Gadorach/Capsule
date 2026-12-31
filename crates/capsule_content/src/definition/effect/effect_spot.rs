use serde::{Deserialize, Serialize};

use super::{SideSpot, SpotJoint};
use crate::definition::common::left_out::is_whole;

/// Where an effect appears on the unit that makes it.
///
/// Its Z axis points where the unit goes, and its Y axis up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EffectSpot {
    /// Whether it appears on one of the points of the body where a power shows, which chance chooses.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_on_any_point: bool,
    /// Joint it appears on, or nothing for the point between the feet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joint: Option<SpotJoint>,
    /// Part of the body it appears on instead of a joint, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// Whether it is on the joint of the other side instead, at the opposite of its X offset, while the body of the unit
    /// is mirrored.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub changes_side: bool,
    /// Whether its height is the one of this joint instead of the vertical.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub leans: bool,
    /// Whether its axes are the ones of this joint.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub turns_with_joint: bool,
    /// Another joint that it has the axes of then, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axes_joint: Option<usize>,
    /// Position from there, along the axes of this joint, or else along its own ones, for a unit of the usual size.
    pub offset: [f32; 3],
    /// Whether it lies on the floor, and does not appear when the unit is too high above it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_on_floor: bool,
    /// How far this floor can be, or nothing for half the height of the unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub floor_reach: Option<f32>,
    /// Joint whose Z axis its Y axis follows, instead of the vertical.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stands_along: Option<usize>,
    /// Where it is on the side of the stage the unit is the nearest to, which it faces the inside from, if it is there.
    /// Its size does not depend on the unit then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<SideSpot>,
    /// Whether how bulky the unit is counts in its size, and in how far the unit goes before it appears again.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub counts_bulk: bool,
    /// Whether the size of the unit counts twice in its size, as what it follows already has it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub counts_size_twice: bool,
    /// What the size of the unit is multiplied by to give the one of the effect.
    #[serde(skip_serializing_if = "is_whole")]
    pub size: f32,
    /// Whether it stays on the unit, whose size it follows, instead of where it appears.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub follows: bool,
}

impl Default for EffectSpot {
    fn default() -> Self {
        Self {
            is_on_any_point: false,
            joint: None,
            part: None,
            changes_side: false,
            leans: false,
            turns_with_joint: false,
            axes_joint: None,
            offset: [0.0; 3],
            is_on_floor: false,
            floor_reach: None,
            stands_along: None,
            side: None,
            counts_bulk: false,
            counts_size_twice: false,
            size: 1.0,
            follows: false,
        }
    }
}

impl EffectSpot {
    /// Tells whether nothing has to be said about it.
    #[must_use]
    pub fn is_usual(&self) -> bool {
        *self == Self::default()
    }
}
