use capsule_content::definition::common::DefinitionId;
use rhai::ParseError;
use thiserror::Error;

/// Why a script cannot be joined with the ones it uses.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum LinkError {
    /// No content gives a script it uses.
    #[error("it uses the script `{script}`, which does not exist")]
    UnknownScript {
        /// The script.
        script: DefinitionId,
    },
    /// A script it uses is not valid.
    #[error("the shared script `{script}` is not valid")]
    InvalidSharedScript {
        /// The script.
        script: DefinitionId,
        /// The failure.
        #[source]
        source: ParseError,
    },
    /// The script itself is not valid.
    #[error("it is not valid")]
    InvalidScript {
        /// The failure.
        #[source]
        source: ParseError,
    },
}
