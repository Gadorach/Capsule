//! Reads the campaign of the disc.

mod battle_reader;
mod campaign_bindings;
mod campaign_importer;
mod campaign_tables;
mod code_reader;
mod dialogue_reader;
mod identifiers;
mod list_reader;
mod number_list;
mod recipe_reader;
mod wave_reader;

pub use campaign_bindings::{CampaignBindings, CodeBinding, OperandKind, OperandMark};
pub(super) use campaign_importer::CampaignImporter;
pub use campaign_tables::CampaignTables;
pub(super) use identifiers::commander_id;

use super::{
    ImportError, RegionProfile,
    audio::{AudioBindings, AudioImporter},
    borg_names::BorgNames,
};
use crate::asset::AssetSource;
use crate::definition::{
    PaletteDefinition,
    audio::{RecordingDefinition, VoiceDefinition},
    campaign::{CommanderDefinition, EventDefinition},
    common::DefinitionId,
};
use capsule_disc::executable::DolExecutable;
use std::collections::BTreeMap;

/// Campaign data needed alongside a pre-imported set of mission definitions.
pub struct CampaignData {
    /// Conditions and scenes between battles.
    pub events: BTreeMap<DefinitionId, EventDefinition>,
    /// Names and the successive forces of each partner.
    pub commanders: BTreeMap<DefinitionId, CommanderDefinition>,
    /// Speaker and clip numbers referenced by dialogue steps.
    pub voices: BTreeMap<DefinitionId, VoiceDefinition>,
    /// Ink and outline colours of the original lettering.
    pub palettes: BTreeMap<DefinitionId, PaletteDefinition>,
    /// Short recordings played during reward reveals.
    pub jingles: BTreeMap<DefinitionId, RecordingDefinition>,
}

impl CampaignData {
    /// Read just the campaign tables, using the disc numbers as borg names.
    ///
    /// # Errors
    /// Fails when the executable or a campaign table cannot be read.
    pub fn load(
        assets: &AssetSource,
        profile: &RegionProfile,
        bindings: &CampaignBindings,
        audio: &AudioBindings,
    ) -> Result<Self, ImportError> {
        let executable = DolExecutable::open(&assets.disc().image)?;
        let sounds = AudioImporter {
            assets,
            executable: &executable,
            tables: &profile.audio,
            bindings: audio,
        };
        let reader = CampaignImporter {
            executable: &executable,
            tables: &profile.campaign,
            bindings,
            borg_names: &BorgNames::default(),
            variant_counts: profile.tables.variant_counts,
            family_count: profile.family_count,
        };
        Ok(Self {
            events: reader.events()?.into_iter().collect(),
            commanders: reader.commanders()?.into_iter().collect(),
            voices: sounds.voices()?.into_iter().collect(),
            palettes: reader.palette()?.into_iter().collect(),
            jingles: sounds.jingles()?.into_iter().collect(),
        })
    }
}
