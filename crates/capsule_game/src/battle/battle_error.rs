use capsule_content::asset::{AssetError, AssetReference, PictureReference};
use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::effect::PicturePart;
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ModelError;
use capsule_simulation::arena::ArenaError;
use capsule_simulation::battle::BattleError;
use capsule_simulation::unit::ProfileError;
use thiserror::Error;

/// Why a battle cannot be shown.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum BattleViewError {
    /// The content has no definition of a kind.
    #[error("the content has no {kind}")]
    NothingToChoose {
        /// The kind.
        kind: DefinitionKind,
    },
    /// A chosen definition does not exist.
    #[error("`{key}` does not exist")]
    UnknownDefinition {
        /// The definition.
        key: DefinitionKey,
    },
    /// A borg does not have the chosen colour.
    #[error("the borg `{borg}` has no colour `{colour}`")]
    UnknownColour {
        /// The borg.
        borg: DefinitionId,
        /// The colour.
        colour: String,
    },
    /// The battle has no unit.
    #[error("a battle needs a unit")]
    NoUnit,
    /// A model cannot be read.
    #[error("cannot read a model")]
    Asset(#[from] AssetError),
    /// A model cannot be shown.
    #[error(transparent)]
    Model(#[from] ModelError),
    /// A picture does not have a part that is shown.
    #[error("the picture `{}` does not have the part {part:?}", asset.file)]
    MissingPart {
        /// The picture.
        asset: Box<AssetReference>,
        /// The part.
        part: PicturePart,
    },
    /// A piece that is shown has no picture.
    #[error("the piece {} of `{}` has no picture", picture.piece, picture.scene.file)]
    MissingPicture {
        /// The piece.
        picture: PictureReference,
    },
    /// The borg cannot be loaded.
    #[error("cannot load a borg")]
    Profile(#[from] ProfileError),
    /// The stage cannot be loaded.
    #[error("cannot load the stage")]
    Arena(#[from] ArenaError),
    /// The battle cannot go on.
    #[error("the battle cannot go on")]
    Battle(#[from] BattleError),
}
