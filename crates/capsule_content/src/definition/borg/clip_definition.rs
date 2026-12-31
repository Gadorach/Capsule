use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::part::ShownPart;
use super::sounds::SoundCue;
use super::{ClipMirror, ClipPlace, FootPlanting, TurnedClips};
use crate::asset::AssetReference;

const fn normal() -> f32 {
    1.0
}

/// A clip of an animation file and the way to play it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipDefinition {
    /// Animation file, or nothing for the one of the borg.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<AssetReference>,
    /// Name of the clip in the file, or nothing to find it by its position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Group of clips in the file.
    #[serde(default)]
    pub group: u8,
    /// Position in the group.
    #[serde(default)]
    pub index: u8,
    /// Side it is played on.
    #[serde(default, skip_serializing_if = "ClipMirror::is_kept")]
    pub mirror: ClipMirror,
    /// Clips it is mixed with when the upper body is turned, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned: Option<TurnedClips>,
    /// Frame the clip starts at, or nothing to go on from the frame of the previous clip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_frame: Option<f32>,
    /// Frame the clip goes back to when it ends, or nothing to stop on the last frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_frame: Option<f32>,
    /// Ticks taken to leave the previous pose.
    #[serde(default)]
    pub blend_ticks: u32,
    /// Whether it stays on its first frame until the previous pose has left, instead of playing meanwhile.
    #[serde(default)]
    pub waits: bool,
    /// Whether the previous clip goes on playing until its pose has left, instead of standing still.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keeps_previous: bool,
    /// Frames played in a tick, or nothing to go on at the speed of the previous clip of the action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<f32>,
    /// Size of the borg compared with the one the clip was made for.
    #[serde(default = "normal")]
    pub scale: f32,
    /// Whether the unit goes where the root of the clip goes, instead of staying in place.
    #[serde(default)]
    pub moves_unit: bool,
    /// Whether the model is seen where the root of the clip goes, the unit staying where it is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub moves_model: bool,
    /// How the legs meet the ground, when they play it.
    #[serde(default, skip_serializing_if = "FootPlanting::is_release")]
    pub planting: FootPlanting,
    /// Whether the head stays turned as it is while the legs play it, instead of following the target.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub holds_head: bool,
    /// Part of the model each held part shows during the clip, when it is not the usual one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<String, ShownPart>,
    /// Sounds it makes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<SoundCue>,
}

impl ClipDefinition {
    /// Where the clip is in its file.
    #[must_use]
    pub fn place(&self) -> ClipPlace {
        ClipPlace {
            name: self.name.clone(),
            group: self.group,
            index: self.index,
        }
    }

    /// Whether it already goes on in the tick it starts in, which only the clips that follow the turn of the upper body do.
    #[must_use]
    pub const fn plays_at_once(&self) -> bool {
        self.turned.is_some()
    }
}
