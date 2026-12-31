use thiserror::Error;

use super::UnknownDye;
use crate::asset::{AssetError, AssetReference};

/// Why what a file holds cannot be shown.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ModelError {
    /// The file, or a picture that takes the place of one of its own, cannot be read.
    #[error(transparent)]
    Asset(#[from] AssetError),
    /// The file is in colours that nothing describes.
    #[error(transparent)]
    Dye(#[from] UnknownDye),
    /// The file has no picture at a position where another one is to replace it.
    #[error("{asset} has no picture {position} to replace")]
    MissingPicture {
        /// The file.
        asset: Box<AssetReference>,
        /// The position.
        position: usize,
    },
}
