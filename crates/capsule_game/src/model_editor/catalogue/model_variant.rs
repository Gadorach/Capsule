use capsule_content::asset::AssetReference;

/// A file that shows a model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelVariant {
    /// Name of its colour, or nothing when the model has a single file.
    pub colour: Option<String>,
    /// The file.
    pub asset: AssetReference,
}

impl ModelVariant {
    /// The file as the list names it, such as `title.arc` or `pl0615.pzz:4`.
    pub fn file_name(&self) -> String {
        let file = self.asset.file.as_str();
        match self.asset.entry {
            Some(entry) => format!("{file}:{entry}"),
            None => file.to_owned(),
        }
    }
}
