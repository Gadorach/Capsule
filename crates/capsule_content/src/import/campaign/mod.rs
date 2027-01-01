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

use super::{ImportError, RegionProfile, borg_names::BorgNames};
use crate::definition::{
    campaign::{CommanderDefinition, EventDefinition},
    common::DefinitionId,
};
use capsule_disc::{executable::DolExecutable, image::DiscImage};
use std::collections::BTreeMap;

/// Campaign data needed alongside a pre-imported set of mission definitions.
pub struct CampaignData {
    /// Conditions and scenes between battles.
    pub events: BTreeMap<DefinitionId, EventDefinition>,
    /// Names and the successive forces of each partner.
    pub commanders: BTreeMap<DefinitionId, CommanderDefinition>,
}

impl CampaignData {
    /// Read just the campaign tables, using the disc numbers as borg names.
    ///
    /// # Errors
    /// Fails when the executable or a campaign table cannot be read.
    pub fn load(
        image: &DiscImage,
        profile: &RegionProfile,
        bindings: &CampaignBindings,
    ) -> Result<Self, ImportError> {
        let executable = DolExecutable::open(image)?;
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
        })
    }
}
