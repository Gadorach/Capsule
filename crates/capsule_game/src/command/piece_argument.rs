use std::num::ParseIntError;
use std::str::FromStr;

use capsule_content::asset::{AssetName, AssetReference, InvalidAssetName};
use thiserror::Error;

use crate::screen::PieceName;

const SEPARATOR: char = ':';

/// The text does not say which piece is meant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum InvalidPieceArgument {
    /// The file cannot exist.
    #[error(transparent)]
    File(#[from] InvalidAssetName),
    /// The text has no position.
    #[error("the position of the piece is missing")]
    MissingPosition,
    /// A position is not a whole number.
    #[error("`{text}` is not a position")]
    Position {
        /// The rejected text.
        text: String,
        /// The failure.
        #[source]
        source: ParseIntError,
    },
}

/// A piece of a file, written as `title.arc:3`, or as `gets.pzz:0:6` when the file is in a container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceArgument(pub PieceName);

impl FromStr for PieceArgument {
    type Err = InvalidPieceArgument;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut fields = text.split(SEPARATOR);
        let file = AssetName::try_from(fields.next().unwrap_or_default().to_owned())?;
        let positions = fields.map(|text| {
            text.parse::<usize>()
                .map_err(|source| InvalidPieceArgument::Position {
                    text: text.to_owned(),
                    source,
                })
        });
        let positions = positions.collect::<Result<Vec<_>, _>>()?;
        let (file, piece) = match positions[..] {
            [piece] => (AssetReference::whole(file), piece),
            [entry, piece] => (AssetReference::inside(file, entry), piece),
            _ => return Err(InvalidPieceArgument::MissingPosition),
        };
        Ok(Self(PieceName { file, piece }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_is_named_by_its_file_and_its_position() {
        let piece = |text: &str| text.parse::<PieceArgument>().map(|piece| piece.0);
        let title = piece("title.arc:3").expect("a piece");
        assert_eq!(
            (title.file.file.as_str(), title.file.entry, title.piece),
            ("title.arc", None, 3)
        );
        let gift = piece("gets.pzz:0:6").expect("a piece");
        assert_eq!((gift.file.entry, gift.piece), (Some(0), 6));
        assert_eq!(piece("title.arc"), Err(InvalidPieceArgument::MissingPosition));
        assert!(matches!(
            piece("title.arc:x"),
            Err(InvalidPieceArgument::Position { .. })
        ));
    }
}
