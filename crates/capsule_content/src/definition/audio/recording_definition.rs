use serde::{Deserialize, Serialize};

use super::RepeatedPart;
use super::played_volume::{full_volume, is_full_volume};
use crate::asset::AssetName;

/// A piece of music, or a jingle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordingDefinition {
    /// Number the game knows it by, or nothing when only its identifier is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<i64>,
    /// File that holds it: ADX, WAV, Ogg Vorbis, FLAC or MP3.
    pub file: AssetName,
    /// How loud it is, from 0 to 1.
    #[serde(default = "full_volume", skip_serializing_if = "is_full_volume")]
    pub volume: f32,
    /// The part to play again and again, or nothing to do as the file says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeats: Option<RepeatedPart>,
}
