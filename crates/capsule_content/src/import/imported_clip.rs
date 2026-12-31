use super::imported_hands::ImportedHands;
use crate::definition::borg::sounds::SoundCue;
use crate::definition::borg::{ClipMirror, FootPlanting};

/// A clip as a script of the disc starts it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ImportedClip {
    /// Whether the clip is in the animation file every borg can play.
    pub(super) is_common: bool,
    pub(super) group: u8,
    pub(super) index: u8,
    /// Side it is played on.
    pub(super) mirror: ClipMirror,
    /// Clips with the upper body turned to the left and to the right, by group and by position.
    pub(super) turned: Option<[(u8, u8); 2]>,
    pub(super) start_frame: Option<f32>,
    pub(super) loop_frame: Option<f32>,
    pub(super) blend_ticks: u32,
    /// Whether it stays on its first frame until the previous pose has left.
    pub(super) waits: bool,
    /// Whether the previous clip goes on playing until its pose has left.
    pub(super) keeps_previous: bool,
    pub(super) speed: Option<f32>,
    /// Size of the borg compared with the one the clip was made for.
    pub(super) scale: f32,
    /// Whether the root of the clip moves the unit.
    pub(super) moves_unit: bool,
    /// How the legs meet the ground.
    pub(super) planting: FootPlanting,
    /// Whether the head stays turned as it is.
    pub(super) holds_head: bool,
    /// The hands of the model it shows.
    pub(super) hands: ImportedHands,
    /// Sounds it makes.
    pub(super) sounds: Vec<SoundCue>,
}
