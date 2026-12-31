use capsule_content::asset::{AssetError, AssetName, PictureReference};
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ModelError;
use capsule_model::font::UnreadableFont;
use capsule_simulation::battle::BattleError;
use capsule_simulation::unit::ProfileError;
use thiserror::Error;

/// Why a scene cannot be used.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ShelfError {
    /// The file cannot be read.
    #[error(transparent)]
    Asset(#[from] AssetError),
    /// The model cannot be shown.
    #[error(transparent)]
    Model(#[from] ModelError),
    /// The movements of a borg cannot be read.
    #[error(transparent)]
    Profile(#[from] ProfileError),
    /// A borg cannot act, or the rules it follows are not valid.
    #[error(transparent)]
    Battle(#[from] BattleError),
    /// No content gives the borg.
    #[error("the borg `{borg}` does not exist")]
    UnknownBorg {
        /// The borg.
        borg: DefinitionId,
    },
    /// The borg has no model of a colour.
    #[error("the borg `{borg}` does not exist in the colour `{colour}`")]
    UnknownColour {
        /// The borg.
        borg: DefinitionId,
        /// The colour.
        colour: String,
    },
    /// The scene has no picture at this position.
    #[error("the scene `{file}` has no picture {piece}", file = picture.scene.file, piece = picture.piece)]
    UnknownPicture {
        /// The picture.
        picture: PictureReference,
    },
    /// The rules have no such picture for the trails.
    #[error("the rules `{rules}` have no picture {picture} for the trails")]
    UnknownRibbon {
        /// The rules of the battles.
        rules: DefinitionId,
        /// Position of the picture.
        picture: usize,
    },
    /// No content tells how to write a name.
    #[error("the lettering `{lettering}` does not exist")]
    UnknownLettering {
        /// Its name.
        lettering: DefinitionId,
    },
    /// None of the fonts of a lettering is there.
    #[error("no font of the lettering `{lettering}` can be read")]
    MissingFont {
        /// The lettering.
        lettering: DefinitionId,
    },
    /// The file is not a font.
    #[error("cannot understand the font `{file}`")]
    Font {
        /// The file.
        file: AssetName,
        /// The failure.
        #[source]
        source: UnreadableFont,
    },
}
