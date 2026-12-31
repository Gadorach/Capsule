use std::io;
use std::path::PathBuf;

use capsule_content::asset::{AssetError, EditFileError, InvalidAssetName};
use capsule_content::definition::common::{DefinitionId, InvalidDefinitionId};
use capsule_content::library::ModelError;
use capsule_content::modification::ModificationError;
use capsule_model::DecodeError;
use capsule_modelling::exchange::ModelExportError;
use capsule_screen::player::PlayerError;
use image::ImageError;
use rhai::EvalAltResult;
use thiserror::Error;
use toml_edit::TomlError;

use crate::settings::SettingsError;

/// Why the editor cannot do what the player asks.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum EditorError {
    /// The name of the mod has no letter and no digit that the name of a folder can have.
    #[error("`{name}` cannot name a mod")]
    Name {
        /// The name.
        name: String,
    },
    /// A mod that the editor has not made has the same identifier.
    #[error("another mod is named `{id}`")]
    TakenName {
        /// The identifier.
        id: DefinitionId,
    },
    /// The mods of the player cannot be read.
    #[error(transparent)]
    Mods(#[from] ModificationError),
    /// A file cannot be read or written.
    #[error(transparent)]
    File(#[from] SettingsError),
    /// A definition cannot be turned into text.
    #[error("cannot turn the changes into text")]
    Text(#[from] toml::ser::Error),
    /// A file does not say anything that can be changed.
    #[error("cannot change what the file says")]
    Rewriting(#[from] TomlError),
    /// A piece of music has a name the mod cannot use.
    #[error(transparent)]
    MusicName(#[from] InvalidDefinitionId),
    /// A picture has a name the mod cannot use.
    #[error(transparent)]
    AssetName(#[from] InvalidAssetName),
    /// A picture cannot be read or copied.
    #[error("cannot read or copy `{}`", path.display())]
    Copy {
        /// The picture, or its copy.
        path: PathBuf,
        /// The failure.
        #[source]
        source: io::Error,
    },
    /// A file that should be a picture is not one.
    #[error("`{}` is not a picture that can be used", path.display())]
    Picture {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: Box<DecodeError>,
    },
    /// A file that should be a model is not one, or one it names is missing.
    #[error("`{}` is not a model that can be used", path.display())]
    Scene {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: Box<DecodeError>,
    },
    /// The graphics card cannot show a picture of that size.
    #[error("`{}` is {longest} pixels long, over the {longest_side} that can be shown", path.display())]
    LongSide {
        /// The picture.
        path: PathBuf,
        /// Its longest side, in pixels.
        longest: usize,
        /// The longest one that can be shown, in pixels.
        longest_side: usize,
    },
    /// The copy of a picture cannot be written.
    #[error("cannot write `{}`", path.display())]
    Export {
        /// The copy.
        path: PathBuf,
        /// The failure.
        #[source]
        source: ImageError,
    },
    /// The copy of a model cannot be made.
    #[error(transparent)]
    ModelExport(#[from] ModelExportError),
    /// What is changed in a model cannot be written or read.
    #[error(transparent)]
    Edit(#[from] EditFileError),
    /// The movements of a model cannot be read.
    #[error(transparent)]
    Asset(#[from] AssetError),
    /// What a screen has besides its script cannot be shown.
    #[error(transparent)]
    Contents(#[from] PlayerError),
    /// The model or the file the pictures come from cannot be read.
    #[error(transparent)]
    Model(#[from] ModelError),
    /// What a screen is given to be opened alone cannot be given to a script.
    #[error("the screen `{screen}` cannot be given what it needs")]
    Arguments {
        /// The screen.
        screen: DefinitionId,
        /// The failure.
        #[source]
        source: Box<EvalAltResult>,
    },
}
