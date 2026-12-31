use capsule_content::asset::AssetError;
use thiserror::Error;

/// Why an arena cannot be loaded.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ArenaError {
    /// A file of collisions cannot be used.
    #[error(transparent)]
    Asset(#[from] AssetError),
}
