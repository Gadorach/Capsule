use std::collections::BTreeSet;

use super::{AssetName, AssetReference};

/// The files whose models have changed since they were read, whatever their colours are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangedFiles(BTreeSet<(AssetName, Option<usize>)>);

impl ChangedFiles {
    /// Adds a file.
    pub fn add(&mut self, asset: &AssetReference) {
        self.0.insert((asset.file.clone(), asset.entry));
    }

    /// Adds other files.
    pub fn extend(&mut self, others: Self) {
        self.0.extend(others.0);
    }

    /// Whether a file is one of them.
    #[must_use]
    pub fn has(&self, asset: &AssetReference) -> bool {
        let mut files = self.0.iter();
        files.any(|(file, entry)| *file == asset.file && *entry == asset.entry)
    }

    /// Whether nothing has changed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_has_changed_in_every_colour() {
        let file: AssetName = "pl00.pzz".to_owned().try_into().expect("a name");
        let asset = AssetReference::inside(file.clone(), 3);
        let mut changed = ChangedFiles::default();
        assert!(changed.is_empty() && !changed.has(&asset));
        changed.add(&asset);
        let red = AssetReference {
            dye: Some("red".parse().expect("an identifier")),
            ..asset
        };
        assert!(changed.has(&red));
        assert!(!changed.has(&AssetReference::inside(file, 4)));
    }
}
