use super::imported_clip::ImportedClip;
use super::imported_hands::ImportedHands;
use super::unit_sounds::ScriptCall;
use crate::definition::borg::ClipMirror;
use crate::definition::borg::sequence::{FeetHeight, StepLength};

/// What a step asks of the camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ShotCall {
    /// Number of the group of shots, the first one being 1.
    pub(super) group: usize,
    /// Ticks they last at most, unless each shot tells it.
    pub(super) ticks: Option<u8>,
}

/// A step of a script of the disc.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct ImportedStep {
    pub(super) clip: Option<ImportedClip>,
    /// Side the current clip goes on with.
    pub(super) mirror: ClipMirror,
    /// Side the unit fights on from here.
    pub(super) side: ClipMirror,
    /// Number of the swing it starts.
    pub(super) swing: Option<usize>,
    /// How the camera shows it.
    pub(super) camera: Option<ShotCall>,
    pub(super) mark: Option<i8>,
    pub(super) link: Option<i8>,
    /// Number of the weapon it draws.
    pub(super) weapon: Option<u8>,
    /// Number of what the equipment of the unit does.
    pub(super) equipment: Option<u8>,
    /// How the unit goes to its target in an attack, or the mark of a movement.
    pub(super) drive: Option<i8>,
    pub(super) aims: Option<bool>,
    pub(super) tilts: Option<bool>,
    pub(super) airborne: Option<bool>,
    /// Whether what the unit starts from here is what it starts in a boost.
    pub(super) boosts: Option<bool>,
    /// Height of the feet from here, until another clip starts.
    pub(super) feet: Option<FeetHeight>,
    /// The hands of the model from here, instead of those of the current clip.
    pub(super) hands: Option<ImportedHands>,
    /// Whether the unit steps heavily when it starts.
    pub(super) treads: bool,
    /// What it asks of the program of its borg.
    pub(super) calls: Vec<ScriptCall>,
    /// Records of the waves of blades it throws.
    pub(super) slashes: Vec<u16>,
    /// Bits of the jets that light up when it starts.
    pub(super) started_jets: u8,
    /// Bits of the jets that go out when it starts.
    pub(super) stopped_jets: u8,
    /// Bits of what can cut the attack short from here.
    pub(super) opened_cancels: u8,
    /// Bits of what can no longer cut the attack short.
    pub(super) closed_cancels: u8,
    /// Whether the script goes back to a place inside a step to come to this one.
    pub(super) repeats: bool,
    pub(super) lasts: StepLength,
    /// Whether the script waits there for the program of its borg.
    pub(super) waits: bool,
}
