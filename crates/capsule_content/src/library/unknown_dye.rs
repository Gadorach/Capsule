use thiserror::Error;

use crate::asset::AssetName;
use crate::definition::common::DefinitionId;

/// A file is shown in colours that nothing describes.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("the file `{file}` takes the colours of `dyes/{dye}`, which does not exist")]
pub struct UnknownDye {
    /// The file.
    pub file: AssetName,
    /// The missing definition.
    pub dye: DefinitionId,
}
