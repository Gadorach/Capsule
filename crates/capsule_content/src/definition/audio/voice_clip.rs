use serde::{Deserialize, Serialize};

use super::MouthStep;
use super::played_volume::{full_volume, is_full_volume};
use crate::asset::AssetName;

/// Something someone says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceClip {
    /// File that holds it: ADX, WAV, Ogg Vorbis, FLAC or MP3.
    pub file: AssetName,
    /// How loud it is, from 0 to 1.
    #[serde(default = "full_volume", skip_serializing_if = "is_full_volume")]
    pub volume: f32,
    /// Milliseconds it counts for whatever its file lasts, when several players do not hear the same one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<u16>,
    /// How the mouth moves, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mouth: Vec<MouthStep>,
}
