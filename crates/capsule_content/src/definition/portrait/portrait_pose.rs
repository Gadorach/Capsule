use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::PlacedPart;
use crate::definition::common::DefinitionId;
use crate::definition::common::left_out::is_unset;

/// How a borg poses, and where it goes on the surface of its icon, whose units are those of the icon.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortraitPose {
    /// The clip or the sequence it plays.
    pub movement: String,
    /// The borg this movement is one of, when it is not its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub movement_of: Option<DefinitionId>,
    /// Ticks since the beginning of the movement.
    pub tick: u32,
    /// How far it goes at each of these ticks, to its left then ahead, which what hangs from it feels.
    #[serde(default, skip_serializing_if = "is_unset")]
    pub speed: [f32; 2],
    /// Its turns around the X, Y and Z axes of the camera, the one around Y coming first and the one around Z last, in
    /// degrees.
    pub turn: [f32; 3],
    /// The place of its model the camera looks at.
    pub focus: [f32; 3],
    /// Distance from there to the camera.
    pub distance: f32,
    /// Units of the icon for each unit of its model, at this place.
    pub size: f32,
    /// Where this place goes, X to the right and Y up.
    pub place: [f32; 2],
    /// The parts it holds that are not seen, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
    /// The slots of the joints of its body that are not seen, without those they carry.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_joints: Vec<usize>,
    /// The parts it holds that are not where its body has them, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub placed: BTreeMap<String, PlacedPart>,
}
