use capsule_content::layer::{DefinitionKey, LayerError};
use thiserror::Error;

use capsule_content::place::FieldPlace;

/// Why a definition cannot be changed.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum BenchError {
    /// The place cannot exist in the definition.
    #[error("`{key}` cannot have anything at `{place}`")]
    Place {
        /// The definition.
        key: DefinitionKey,
        /// The place.
        place: FieldPlace,
    },
    /// The definitions of the mod cannot be put on top of the others.
    #[error(transparent)]
    Layer(#[from] LayerError),
}
