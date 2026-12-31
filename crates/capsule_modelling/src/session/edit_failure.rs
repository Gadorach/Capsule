use capsule_model::edit::SurfaceEditError;
use thiserror::Error;

use crate::operation::OperationRefusal;

/// Why something cannot be done to a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum EditFailure {
    /// It cannot be done to what is selected.
    #[error(transparent)]
    Refused(#[from] OperationRefusal),
    /// The geometry of a part does not fit the file of the model.
    #[error("the geometry does not fit the file of the model")]
    Broken(#[from] SurfaceEditError),
}
