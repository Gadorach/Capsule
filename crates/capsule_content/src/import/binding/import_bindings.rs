use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::{
    BorgBindings, GlowBindings, LightFadeBindings, RulesBindings, RumbleBindings, ShotBindings, StageBindings,
};
use crate::definition::common::DefinitionId;
use crate::import::ImportError;
use crate::import::audio::AudioBindings;
use crate::import::campaign::CampaignBindings;
use crate::import::effect::EffectBindings;
use crate::import::mind::MindBindings;
use crate::import::own_borg_bindings::OwnBorgBindings;
use crate::import::record::TableBinding;
use crate::layer::typed_text;

/// How the files and the tables of the disc become definitions.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportBindings {
    /// For borgs.
    pub borgs: BorgBindings,
    /// For stages.
    pub stages: StageBindings,
    /// For rules.
    pub rules: RulesBindings,
    /// For the vibration of the controllers.
    pub rumble: RumbleBindings,
    /// For the ways the camera shows what the units do.
    pub camera_shots: ShotBindings,
    /// For the changes of the lights of a battle.
    pub light_fades: LightFadeBindings,
    /// Colours added to the units for a moment.
    pub glows: GlowBindings,
    /// For the campaign.
    pub campaign: CampaignBindings,
    /// For the units the machine plays.
    pub minds: MindBindings,
    /// For what is heard.
    pub audio: AudioBindings,
    /// For what is only seen in a battle.
    pub effects: EffectBindings,
    /// For the tables that place things on the screens.
    #[serde(default)]
    pub layouts: BTreeMap<DefinitionId, TableBinding>,
}

impl ImportBindings {
    /// Reads the file for everything, and the folder with a file for each borg.
    ///
    /// # Errors
    /// Fails when a file is unreadable or not valid.
    pub fn read(path: &Path, borgs: &Path) -> Result<Self, ImportError> {
        let text = fs::read_to_string(path).map_err(|source| ImportError::Unreadable {
            path: path.to_owned(),
            source,
        })?;
        let mut bindings: Self = typed_text(&text).map_err(|source| ImportError::InvalidFile {
            path: path.to_owned(),
            source: Box::new(source),
        })?;
        bindings.borgs.own = OwnBorgBindings::read_folder(borgs)?;
        Ok(bindings)
    }
}
