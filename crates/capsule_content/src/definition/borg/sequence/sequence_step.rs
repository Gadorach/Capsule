use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{CameraCue, FeetHeight, SequenceCall, StepLength};
use crate::definition::audio::SoundName;
use crate::definition::borg::part::ShownPart;
use crate::definition::borg::{ClipDefinition, ClipMirror};
use crate::definition::common::DefinitionId;

/// Name a step gives instead of a swing to stop the current one.
pub const NO_SWING: &str = "none";

/// A part of a sequence.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SequenceStep {
    /// Clip it starts, or nothing to go on with the current one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clip: Option<ClipDefinition>,
    /// Side the current clip goes on with.
    pub mirror: ClipMirror,
    /// Side the unit fights on from here, for the borgs that have two.
    #[serde(skip_serializing_if = "ClipMirror::is_kept")]
    pub side: ClipMirror,
    /// Swing it starts, by its name in the borg, or [`NO_SWING`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swing: Option<String>,
    /// What it asks the camera to show.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera: Option<CameraCue>,
    /// Number the actions wait for, such as the moment to shoot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<i32>,
    /// Second number the actions wait for, such as the moment another attack can follow.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<i32>,
    /// Weapon the unit draws from here, 0 being none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weapon: Option<u32>,
    /// What the equipment of the unit does from here, by a number whose meaning belongs to its borg, 0 being nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equipment: Option<u32>,
    /// Share of the way to the target the unit covers from here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drive: Option<f32>,
    /// Whether the unit keeps turning to its target.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aims: Option<bool>,
    /// Whether the clip moves the unit from here on, or nothing when that stays as the clip says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moves_unit: Option<bool>,
    /// Whether the unit loses what speed it has when it starts.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stops: bool,
    /// Whether its whole body tilts up or down to its target.
    pub tilts: Option<bool>,
    /// Whether the unit counts as being in the air.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub airborne: Option<bool>,
    /// Whether what the unit starts from here is what it starts in a boost.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boosts: Option<bool>,
    /// Height of the feet from here, until another clip starts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feet: Option<FeetHeight>,
    /// Part of the model each held part shows from here, until another clip starts.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<String, ShownPart>,
    /// Whether the unit steps heavily when it starts.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub treads: bool,
    /// What the unit shoots when it starts, by its names in the borg.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fires: Vec<String>,
    /// What the unit shows when it starts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shows: Vec<DefinitionId>,
    /// What the unit goes on showing from here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub starts_sights: Vec<DefinitionId>,
    /// What it shows no more from here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stops_sights: Vec<DefinitionId>,
    /// Sounds heard when it starts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<SoundName>,
    /// Sounds the unit holds that start again when it starts, by their names.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub restarts: Vec<String>,
    /// Jets that light up when it starts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub starts_jets: Vec<u32>,
    /// Jets that go out when it starts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stops_jets: Vec<u32>,
    /// Whether the trails of the weapons end when it starts.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ends_trails: bool,
    /// Trails the weapons leave from here, by their names in the borg.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub starts_trails: Vec<String>,
    /// Numbers of what the actions do when it starts, such as shooting.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub signals: Vec<u32>,
    /// What it asks its borg for that no part of the borg answers, unless an action or a projectile waits for its number.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unanswered: Vec<SequenceCall>,
    /// What can cut the attack short from here, once it has touched something, such as `jump`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub opens: Vec<String>,
    /// What can no longer cut the attack short from here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub closes: Vec<String>,
    /// Whether the sequence goes back as it comes to the step, as it does after its last one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub repeats: bool,
    /// What ends the step.
    pub lasts: StepLength,
    /// Whether the sequence is over with the step, until its action makes it go on.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub waits: bool,
}
