//! A player who goes through the campaign.

mod battle_record;
mod battle_tally;
mod campaign_plan;
mod campaign_player;
mod campaign_record;
mod force_building;
mod map_road;
mod mission_record;
mod mission_start;
mod partner_choice;
mod rehearsal_error;

pub use battle_record::BattleRecord;
pub use battle_tally::BattleTally;
pub use campaign_plan::{CampaignPlan, LossPlan};
pub use campaign_player::CampaignPlayer;
pub use campaign_record::CampaignRecord;
pub use mission_record::MissionRecord;
pub use mission_start::MissionStart;
pub use rehearsal_error::RehearsalError;
