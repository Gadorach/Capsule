use serde::{Deserialize, Serialize};

use super::{
    EffectGather, EffectPiece, EffectReturn, EffectSpot, EffectSpray, EffectWhirl, PicturePart, StruckSpot,
};
use crate::asset::AssetReference;
use crate::definition::common::DefinitionId;

/// Something that is only seen, for a moment, and touches nothing.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EffectDefinition {
    /// Scene its pieces are in, or nothing for the file that holds the model of the unit that makes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene: Option<AssetReference>,
    /// The only part of this scene that is shown, when the scene is a picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<PicturePart>,
    /// Where it appears when a unit makes it.
    #[serde(skip_serializing_if = "EffectSpot::is_usual")]
    pub spot: EffectSpot,
    /// Where it is when what is struck makes it.
    #[serde(skip_serializing_if = "StruckSpot::is_usual")]
    pub struck_spot: StruckSpot,
    /// How it appears again as long as a unit goes on making it, instead of once in each tick.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub again: Option<EffectReturn>,
    /// Whether its time goes as fast as the one of the unit that makes it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keeps_unit_time: bool,
    /// Whether it goes on while the unit that makes it stands still.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub goes_on: bool,
    /// Whether its size is always the same, whatever makes it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keeps_size: bool,
    /// Whether it keeps the axes of the stage, whatever makes it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub keeps_axes: bool,
    /// Whether it turns its Z axis to the camera, whatever makes it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub faces_camera: bool,
    /// Whether chance turns it around its Y axis.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub has_any_heading: bool,
    /// Most of them there can be at once, the oldest one going when another one appears.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at_most: Option<usize>,
    /// How the lights of the stage change when it appears, if they do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light_fade: Option<DefinitionId>,
    /// Whether chance chooses one of its pieces each time, the others being left out.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub shows_one: bool,
    /// Pieces that swell and fade where it is.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<EffectPiece>,
    /// Pieces it throws around.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sprays: Vec<EffectSpray>,
    /// Pieces that rush to it, as long as a unit goes on showing it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gathers: Vec<EffectGather>,
    /// Pieces that whirl around it, as long as a unit goes on showing it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub whirls: Vec<EffectWhirl>,
}

impl EffectDefinition {
    /// Whether it is seen as long as a unit goes on making it, instead of for a moment.
    #[must_use]
    pub fn lasts(&self) -> bool {
        !self.gathers.is_empty()
            || !self.whirls.is_empty()
            || self.pieces.iter().any(|piece| piece.ticks.is_none())
    }
}
