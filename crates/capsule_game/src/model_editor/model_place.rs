use capsule_content::asset::AssetReference;

use super::HeldKeys;
use super::catalogue::ModelVariant;

/// Something that the editor of the models can show.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelPlace {
    /// The name of a model, its identifier or its file.
    pub name: String,
    /// The keys to choose, or nothing to see all of it at rest.
    pub keys: Option<HeldKeys>,
}

impl ModelPlace {
    /// Keys of the model that a file has.
    pub fn held(file: &AssetReference, keys: HeldKeys) -> Self {
        let variant = ModelVariant {
            colour: None,
            asset: file.clone(),
        };
        Self {
            name: variant.file_name(),
            keys: Some(keys),
        }
    }
}

impl From<String> for ModelPlace {
    fn from(name: String) -> Self {
        Self { name, keys: None }
    }
}
