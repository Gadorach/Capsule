use image::ImageError;
use thiserror::Error;

/// Why a scene cannot be written for the modelling programs.
#[derive(Debug, Error)]
pub enum ExportError {
    /// One of its images cannot be written.
    #[error("the image `{name}` cannot be written")]
    Image {
        /// Name of the image.
        name: String,
        /// What is wrong with it.
        source: ImageError,
    },
    /// An image, or the whole scene, is larger than what a file of the game can have.
    #[error("the model is too large for a file of the game")]
    Size,
    /// The text of the file cannot be made.
    #[error("the text of the glTF file cannot be written")]
    Text(#[from] gltf::json::Error),
    /// The file cannot be put in one piece.
    #[error("the glTF file cannot be written")]
    File(#[from] gltf::Error),
    /// The nodes of the file cannot be written.
    #[error("the FBX file cannot be written: {reason}")]
    Nodes {
        /// What the library says, whose errors stay in the thread that has them.
        reason: String,
    },
}

impl From<fbxcel::writer::v7400::binary::Error> for ExportError {
    fn from(error: fbxcel::writer::v7400::binary::Error) -> Self {
        Self::Nodes {
            reason: error.to_string(),
        }
    }
}
