use std::io;
use std::path::PathBuf;

use capsule_disc::archive::AfsArchiveError;
use capsule_disc::bytes::OutOfBounds;
use capsule_disc::executable::{Address, DolExecutableError};
use capsule_disc::image::DiscImageError;
use thiserror::Error;

use super::chain::ChainError;
use super::layout::LayoutError;
use super::projectile_change::ProjectileChangeError;
use super::{InvalidBorgKind, ProjectileFormat};
use crate::asset::{AssetError, AssetName, InvalidAssetName};
use crate::definition::common::{DefinitionId, InvalidDefinitionId};
use crate::layer::{DefinitionKey, LayerError};

/// Why the disc cannot be imported.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ImportError {
    /// A file of the game cannot be read.
    #[error("cannot read `{path}`", path = path.display())]
    Unreadable {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: io::Error,
    },
    /// A file of the game is not valid.
    #[error("cannot parse `{path}`", path = path.display())]
    InvalidFile {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: Box<toml::de::Error>,
    },
    /// The file of a borg is not valid.
    #[error("cannot use the file of `{borg}`")]
    InvalidBorg {
        /// The borg.
        borg: DefinitionId,
        /// The failure.
        #[source]
        source: Box<toml::de::Error>,
    },
    /// The files of the borgs cannot complete each other.
    #[error(transparent)]
    Borgs(Box<LayerError>),
    /// A file is not named after a borg of the disc.
    #[error("the name of `{path}` is not valid", path = path.display())]
    InvalidFileName {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: InvalidBorgKind,
    },
    /// No profile describes the disc.
    #[error("the disc `{game_id}` is not supported; supported discs: {}", known.join(", "))]
    UnknownDisc {
        /// Identifier of the disc.
        game_id: String,
        /// Supported discs.
        known: Vec<String>,
    },
    /// The disc cannot be read.
    #[error(transparent)]
    Disc(#[from] DiscImageError),
    /// The archive of the disc cannot be read.
    #[error(transparent)]
    Archive(#[from] AfsArchiveError),
    /// The tables of the game cannot be read.
    #[error(transparent)]
    Executable(#[from] DolExecutableError),
    /// A file of the disc cannot be read.
    #[error(transparent)]
    Asset(#[from] AssetError),
    /// The statistics of a borg are too short.
    #[error("the statistics of `{borg}` are too short")]
    ShortStatistics {
        /// The borg.
        borg: DefinitionId,
        /// The failure.
        #[source]
        source: OutOfBounds,
    },
    /// The shapes of the body of a borg are too short.
    #[error("the shapes of the body of `{borg}` are too short")]
    ShortColliders {
        /// The borg.
        borg: DefinitionId,
        /// The failure.
        #[source]
        source: OutOfBounds,
    },
    /// The list of what stands on a stage and can be broken is damaged.
    #[error("the list of obstacles `{file}` is damaged")]
    DamagedObstacles {
        /// The file of the list.
        file: AssetName,
        /// The failure.
        #[source]
        source: OutOfBounds,
    },
    /// The volumes of what the stages are made of are damaged.
    #[error("the volumes of what stands on the stages are damaged")]
    DamagedVolumes {
        /// The failure.
        #[source]
        source: OutOfBounds,
    },
    /// The files of a bank of short sounds do not go together.
    #[error("the bank of short sounds `{bank}` is damaged")]
    DamagedBank {
        /// The bank.
        bank: String,
        /// The failure.
        #[source]
        source: OutOfBounds,
    },
    /// A name of the disc cannot name a definition.
    #[error(transparent)]
    InvalidId(#[from] InvalidDefinitionId),
    /// A name of the disc cannot name an asset.
    #[error(transparent)]
    InvalidAsset(#[from] InvalidAssetName),
    /// The function that prepares a borg does not say where its tables are.
    #[error("cannot find the tables of `{borg}`")]
    MissingTables {
        /// The borg.
        borg: DefinitionId,
    },
    /// The archives have no file of a number the game uses.
    #[error("the archives have no file {number}")]
    MissingFile {
        /// Number of the file.
        number: u32,
    },
    /// The campaign uses a code nothing describes.
    #[error("the campaign uses the unknown code {code:#04x} with {operands} operands")]
    UnknownCode {
        /// The code.
        code: u8,
        /// Number of values after it.
        operands: usize,
    },
    /// A function that chooses numbers does something else.
    #[error("the instruction {code:#010x} at {address} is not one of a choice")]
    UnknownInstruction {
        /// Place of the instruction.
        address: Address,
        /// The instruction.
        code: u32,
    },
    /// A function that chooses numbers does not end.
    #[error("the choice at {function} does not end")]
    EndlessChoice {
        /// Place of the function.
        function: Address,
    },
    /// A mission has no battle.
    #[error("the mission {mission} has no battle")]
    MissingBattle {
        /// Number of the mission.
        mission: u32,
    },
    /// The profile of the disc does not say where a table of projectiles is.
    #[error("the profile of the disc has no table for the projectiles of `{borg}` that are {format:?}")]
    MissingProjectileTable {
        /// The borg.
        borg: DefinitionId,
        /// What the table holds.
        format: ProjectileFormat,
    },
    /// The profile of the disc does not say where a table of effects is.
    #[error("the profile of the disc has no table `{table}` for the effect `{effect}`")]
    MissingEffectTable {
        /// The effect.
        effect: DefinitionId,
        /// Name of the table.
        table: String,
    },
    /// The disc has a shadow whose shape has no name.
    #[error("the bindings have no name for the outline {outline} of the shadows of the kind {kind}")]
    UnknownShadow {
        /// Its kind.
        kind: u16,
        /// Number of its outline.
        outline: u16,
    },
    /// The layout of a projectile or of a part does not suit the disc.
    #[error("cannot read a projectile or a part of `{borg}`")]
    Layout {
        /// The borg.
        borg: DefinitionId,
        /// The failure.
        #[source]
        source: Box<LayoutError>,
    },
    /// A chain of joints of a borg cannot be read.
    #[error("cannot read a chain of joints of `{borg}`")]
    Chain {
        /// The borg.
        borg: DefinitionId,
        /// The failure.
        #[source]
        source: ChainError,
    },
    /// What a borg changes in a projectile does not suit it.
    #[error("cannot change a projectile of `{borg}`")]
    ProjectileChange {
        /// The borg.
        borg: DefinitionId,
        /// The failure.
        #[source]
        source: Box<ProjectileChangeError>,
    },
    /// The definition cannot be written as a table.
    #[error("cannot write the definition `{key}`")]
    Unwritable {
        /// The definition.
        key: DefinitionKey,
        /// The failure.
        #[source]
        source: toml::ser::Error,
    },
}
