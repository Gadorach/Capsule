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
    /// Movie entries in the region's recording archive.
    pub films: BTreeMap<DefinitionId, crate::definition::FilmDefinition>,
    /// Indices into the shared miniature scene, for the partner chooser.
    pub icons: BTreeMap<DefinitionId, usize>,
    /// Normal-colour GF prices for drawing Challenge teams before loading models.
    pub normal_costs: BTreeMap<DefinitionId, u16>,
    /// Tribe and rarity of each colour, in disc order, for inventory sorting.
    pub collection: BTreeMap<DefinitionId, (u16, [u16; 6])>,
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
        let executable =
            DolExecutable::open_checked(&assets.disc().image, profile.executable_sha256.as_deref())?;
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
        let mut icons = BTreeMap::new();
        let mut normal_costs = BTreeMap::new();
        let mut collection = BTreeMap::new();
        for family in 0..profile.family_count {
            let table = executable.table_pointer(profile.tables.icons, family)?;
            let costs = executable.table_pointer(profile.tables.energy_costs, family)?;
            let tribes = executable.table_pointer(profile.tables.affinities, family)?;
            let rarities = executable.table_pointer(profile.tables.rarities, family)?;
            let count = executable.u8(profile.tables.variant_counts.offset(family))?;
            for variant in 0..count {
                let number = ((family as u16) << 8) | u16::from(variant);
                let id = identifiers::borg_id(number)?;
                let slot = u32::from(variant);
                // The first of the six halfwords per variant is normal.
                if let Some(costs) = costs {
                    normal_costs.insert(id.clone(), executable.u16(costs.offset(slot * 12))?);
                }
                if let Some(table) = table {
                    let index = executable.u32(table.offset(slot * 4))?;
                    icons.insert(id.clone(), index as usize);
                }
                let tribe = tribes
                    .map(|p| executable.u16(p.offset(slot * 2)))
                    .transpose()?
                    .unwrap_or(0);
                let mut rarity = [0; 6];
                if let Some(table) = rarities {
                    for (i, value) in rarity.iter_mut().enumerate() {
                        *value = executable.u16(table.offset((slot * 6 + i as u32) * 2))?;
                    }
                }
                collection.insert(id, (tribe, rarity));
            }
        }
        Ok(Self {
            collection,
            icons,
            normal_costs,
            events: reader.events()?.into_iter().collect(),
            commanders: reader.commanders()?.into_iter().collect(),
            voices: sounds.voices()?.into_iter().collect(),
            palettes: reader.palette()?.into_iter().collect(),
            jingles: sounds.jingles()?.into_iter().collect(),
            films: super::film_table::read_films(
                &executable,
                profile.audio.films,
                &profile.audio.archive,
                &audio.films,
            )?
            .into_iter()
            .collect(),
        })
    }
}
