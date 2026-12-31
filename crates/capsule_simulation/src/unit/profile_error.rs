use capsule_content::asset::AssetError;
use capsule_content::definition::common::DefinitionId;
use rhai::EvalAltResult;
use thiserror::Error;

/// Why a borg cannot fight.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ProfileError {
    /// A file cannot be read.
    #[error(transparent)]
    Asset(#[from] AssetError),
    /// A clip is in no file.
    #[error("the clip `{clip}` of `{borg}` has no animation file")]
    NoAnimationFile {
        /// The borg.
        borg: DefinitionId,
        /// The clip.
        clip: String,
    },
    /// The definition cannot be given to the scripts.
    #[error("cannot give the definition of `{borg}` to the scripts")]
    Script {
        /// The borg.
        borg: DefinitionId,
        /// The failure.
        #[source]
        source: Box<EvalAltResult>,
    },
}
