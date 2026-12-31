use capsule_model::edit::ModelEdit;

use crate::asset::AssetOrigin;

/// What a mod changes in the model of a file.
#[derive(Debug, Clone, PartialEq)]
pub struct AssetEdit {
    /// Whose changes they are.
    pub owner: AssetOrigin,
    /// The changes.
    pub edit: ModelEdit,
}
