use serde::{Deserialize, Serialize};

use super::played_volume::{full_volume, is_full_volume};
use crate::asset::{AssetName, AssetReference};

/// One of the files a short sound is made of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundLayer {
    /// File that holds it: ADX, WAV, Ogg Vorbis, FLAC, MP3, or the sounds of a bank of the disc.
    pub file: AssetName,
    /// Description of the bank and position of the sound in it, or nothing when the file holds one sound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank: Option<AssetReference>,
    /// How loud it is, from 0 to 1.
    #[serde(default = "full_volume", skip_serializing_if = "is_full_volume")]
    pub volume: f32,
    /// Its place from the left, -1, to the right, 1.
    #[serde(default, skip_serializing_if = "is_centred")]
    pub pan: f32,
    /// Seconds it takes to fade when something ends it.
    #[serde(default, skip_serializing_if = "is_immediate")]
    pub release: f64,
    /// Channel it shares with other sounds, or nothing when it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<usize>,
    /// Whether it ends the other sounds of its channel.
    #[serde(default)]
    pub is_exclusive: bool,
    /// Rank among the sounds of its channel: an exclusive one does not start over a higher one.
    #[serde(default)]
    pub priority: u8,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde gives a reference")]
fn is_centred(pan: &f32) -> bool {
    pan.abs() < f32::EPSILON
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde gives a reference")]
fn is_immediate(release: &f64) -> bool {
    *release <= 0.0
}
