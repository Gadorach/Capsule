use capsule_model::edit::ModelEditError;
use capsule_model::interchange::ExportError;
use thiserror::Error;

/// Why a model cannot be written for the modelling programs.
#[derive(Debug, Error)]
pub enum ModelExportError {
    /// What has been changed does not fit its file.
    #[error("the changes do not fit the model")]
    Changes(#[from] ModelEditError),
    /// The file cannot be made.
    #[error("the model cannot be written")]
    File(#[from] ExportError),
}
