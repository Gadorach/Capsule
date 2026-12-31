//! What the game remembers about the player.

mod account_file;
mod display_settings;
mod gift_folder;
mod online_settings;
mod player_settings;
mod save_file;
mod save_files;
mod settings_error;
mod sound_settings;
mod text_file;
mod user_folder;

pub use account_file::{AccountFile, StoredAccount};
pub use display_settings::DisplaySettings;
pub use gift_folder::GiftFolder;
pub use online_settings::OnlineSettings;
pub use player_settings::{PlayerSettings, SavedBattle};
use save_file::SaveFile;
pub use save_files::SaveFiles;
pub use settings_error::SettingsError;
pub use sound_settings::SoundSettings;
pub(crate) use text_file::{read_file, write_file};
pub use user_folder::UserFolder;
