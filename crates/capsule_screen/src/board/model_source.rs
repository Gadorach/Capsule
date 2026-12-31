use std::fmt;

use capsule_content::asset::{AssetReference, ChangedFiles, PictureReference};
use capsule_content::definition::common::DefinitionId;
use capsule_model::scene::{PictureArea, RingShape};

/// Where the surfaces of something a screen shows come from.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ModelSource {
    /// A file as it is.
    File(AssetReference),
    /// The only thing of a file that is kept.
    Kept {
        /// The file.
        asset: AssetReference,
        /// What is kept of it.
        piece: KeptPiece,
    },
    /// A picture that is not in a scene.
    Picture(AssetReference),
    /// A plain surface, which comes from no file.
    Plain,
    /// The picture of a name, which comes from a font.
    Lettering {
        /// How it is written.
        style: DefinitionId,
        /// The name.
        text: String,
    },
    /// Something written around a ring, which comes from a font.
    Ring {
        /// How it is written.
        style: DefinitionId,
        /// What it says.
        text: String,
        /// The ring.
        shape: RingShape,
    },
    /// The ribbon of the trails.
    Ribbon {
        /// The rules of the battles that say how they look.
        rules: DefinitionId,
        /// What shows it, by its position in the pictures of the rules, or nothing for a plain colour.
        picture: Option<usize>,
    },
    /// A plain surface that is not everywhere as opaque.
    Shade {
        /// Opacity of its top.
        top: u8,
        /// Opacity of its bottom.
        bottom: u8,
    },
}

/// What is made of a piece of a scene, which is then alone.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum KeptPiece {
    /// The piece, with another picture than its own.
    Repainted {
        /// Position of the piece in its scene.
        piece: usize,
        /// The piece the picture is taken from.
        picture: PictureReference,
    },
    /// A part of its picture.
    Area {
        /// Position of the piece in its scene.
        piece: usize,
        /// The part.
        area: PictureArea,
    },
}

impl ModelSource {
    /// The file something comes from and its position there, `piece` being its position in what is kept of the file.
    #[must_use]
    pub const fn piece_of_file(&self, piece: usize) -> Option<(&AssetReference, usize)> {
        match self {
            Self::File(asset) => Some((asset, piece)),
            Self::Kept { asset, piece } => {
                let (KeptPiece::Repainted { piece, .. } | KeptPiece::Area { piece, .. }) = piece;
                Some((asset, *piece))
            }
            Self::Picture(_)
            | Self::Plain
            | Self::Lettering { .. }
            | Self::Ring { .. }
            | Self::Ribbon { .. }
            | Self::Shade { .. } => None,
        }
    }

    /// Whether it may not be as it was any more, some files having changed.
    #[must_use]
    pub fn comes_from(&self, changed: &ChangedFiles) -> bool {
        match self {
            Self::File(asset) | Self::Picture(asset) => changed.has(asset),
            Self::Kept { asset, piece } => {
                let picture = match piece {
                    KeptPiece::Repainted { picture, .. } => Some(&picture.scene),
                    KeptPiece::Area { .. } => None,
                };
                changed.has(asset) || picture.is_some_and(|picture| changed.has(picture))
            }
            Self::Ribbon { picture, .. } => picture.is_some(),
            Self::Plain | Self::Lettering { .. } | Self::Ring { .. } | Self::Shade { .. } => false,
        }
    }
}

impl From<AssetReference> for ModelSource {
    fn from(asset: AssetReference) -> Self {
        Self::File(asset)
    }
}

impl fmt::Display for ModelSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(asset) | Self::Kept { asset, .. } | Self::Picture(asset) => {
                write!(formatter, "`{}`", asset.file)
            }
            Self::Lettering { text, .. } => write!(formatter, "the name `{text}`"),
            Self::Ring { text, .. } => write!(formatter, "the name `{text}` around a ring"),
            Self::Ribbon { rules, .. } => write!(formatter, "a ribbon of the rules `{rules}`"),
            Self::Plain | Self::Shade { .. } => formatter.write_str("a plain surface"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_is_named_after_its_file() {
        let asset = AssetReference::whole("titles.tpl".to_owned().try_into().expect("a name"));
        assert_eq!(ModelSource::from(asset).to_string(), "`titles.tpl`");
        assert_eq!(ModelSource::Plain.to_string(), "a plain surface");
    }

    #[test]
    fn what_is_kept_of_a_file_is_still_a_piece_of_it() {
        let asset = AssetReference::whole("titles.arc".to_owned().try_into().expect("a name"));
        let whole = ModelSource::from(asset.clone());
        assert_eq!(whole.piece_of_file(4), Some((&asset, 4)));
        let kept = ModelSource::Kept {
            asset: asset.clone(),
            piece: KeptPiece::Repainted {
                piece: 7,
                picture: PictureReference {
                    scene: asset.clone(),
                    piece: 2,
                },
            },
        };
        assert_eq!(kept.piece_of_file(0), Some((&asset, 7)));
        assert_eq!(ModelSource::Plain.piece_of_file(0), None);
    }
}
