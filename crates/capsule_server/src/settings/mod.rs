//! What the owner of the server chooses, in files that the server writes the first time.

mod data_folder;
mod network_settings;
mod patience;
mod ranking_settings;
mod server_settings;
mod settings_error;
mod tournament_plan;
mod update_settings;

pub use data_folder::DataFolder;
pub use network_settings::NetworkSettings;
pub use patience::Patience;
pub use ranking_settings::RankingSettings;
pub use server_settings::ServerSettings;
pub use settings_error::SettingsError;
pub use tournament_plan::TournamentPlan;
pub use update_settings::UpdateSettings;
