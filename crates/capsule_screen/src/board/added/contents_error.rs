use capsule_content::asset::PictureReference;
use thiserror::Error;

use crate::shelf::ShelfError;

/// Why something of the contents of a screen cannot be shown.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ContentsError {
    /// A layer needs a scene that cannot be read.
    #[error("the layer `{layer}` cannot be shown")]
    Layer {
        /// The layer.
        layer: String,
        /// The failure.
        #[source]
        source: Box<ShelfError>,
    },
    /// A piece needs something that cannot be read.
    #[error("the piece `{piece}` cannot be shown")]
    Piece {
        /// The piece.
        piece: String,
        /// The failure.
        #[source]
        source: Box<ShelfError>,
    },
    /// The file of a piece does not have it.
    #[error("the piece `{piece}` is missing: the scene `{file}` has {count} of them", file = asked.scene.file)]
    MissingPiece {
        /// The piece of the contents.
        piece: String,
        /// The piece of the file.
        asked: Box<PictureReference>,
        /// Number of pieces the file has.
        count: usize,
    },
}
