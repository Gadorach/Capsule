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
