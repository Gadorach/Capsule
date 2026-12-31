use std::collections::BTreeMap;

use super::{CarriedModificationError, CarriedReach, Modification, ModificationManifest};
use crate::definition::common::DefinitionId;
use crate::folder::{ContentFolder, MemoryFolder};

/// A mod whose files are only in memory, which is on whatever the player has chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarriedModification {
    manifest: ModificationManifest,
    files: ContentFolder,
    reach: CarriedReach,
}

impl CarriedModification {
    /// A mod that has some files, by their paths from its folder, whose folders are parted by `/`.
    ///
    /// # Errors
    /// Fails when the manifest is missing or not valid, or when the mod needs another one.
    pub fn new(
        files: BTreeMap<String, Vec<u8>>,
        reach: CarriedReach,
    ) -> Result<Self, CarriedModificationError> {
        let manifest = files.get(Modification::MANIFEST_FILE);
        let manifest = str::from_utf8(manifest.ok_or(CarriedModificationError::MissingManifest)?)?;
        let manifest: ModificationManifest = toml::from_str(manifest)
            .map_err(|source| CarriedModificationError::InvalidManifest(Box::new(source)))?;
        if let Some(needed) = manifest.requires.first() {
            return Err(CarriedModificationError::Dependent {
                id: manifest.id.clone(),
                needed: needed.clone(),
            });
        }
        let files = MemoryFolder::new(manifest.id.to_string(), files);
        Ok(Self {
            manifest,
            files: ContentFolder::Memory(files),
            reach,
        })
    }

    /// Unique name.
    #[must_use]
    pub const fn id(&self) -> &DefinitionId {
        &self.manifest.id
    }

    /// What the mod says about itself.
    #[must_use]
    pub const fn manifest(&self) -> &ModificationManifest {
        &self.manifest
    }

    /// What the mod can change.
    #[must_use]
    pub const fn reach(&self) -> CarriedReach {
        self.reach
    }

    /// Folder of the definitions, which the mod can lack.
    #[must_use]
    pub fn definitions_folder(&self) -> ContentFolder {
        self.files.join(Modification::DEFINITIONS_FOLDER)
    }

    /// Folder of the assets, which the mod can lack.
    #[must_use]
    pub fn assets_folder(&self) -> ContentFolder {
        self.files.join(Modification::ASSETS_FOLDER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carried(manifest: &[u8]) -> Result<CarriedModification, CarriedModificationError> {
        let files = [
            ("mod.toml", manifest),
            ("content/borgs/fox.toml", b""),
            ("assets/fox.glb", b""),
        ];
        let files = files.map(|(path, content)| (path.to_owned(), content.to_vec()));
        CarriedModification::new(files.into(), CarriedReach::Additions)
    }

    #[test]
    fn a_mod_is_read_from_its_files() {
        let carried = carried(b"id = 'fox'\nname = 'Fox'\nversion = '1'").expect("a valid mod");
        assert_eq!(carried.id().as_str(), "fox");
        assert!(carried.definitions_folder().contains("borgs/fox.toml"));
        assert!(carried.assets_folder().contains("fox.glb"));
    }

    #[test]
    fn a_manifest_has_to_be_there_and_valid() {
        let none = CarriedModification::new(BTreeMap::new(), CarriedReach::Everything);
        assert!(matches!(none, Err(CarriedModificationError::MissingManifest)));
        assert!(matches!(
            carried(&[0xff]),
            Err(CarriedModificationError::UnreadableManifest(_))
        ));
        assert!(matches!(
            carried(b"id = 'fox'"),
            Err(CarriedModificationError::InvalidManifest(_))
        ));
    }

    #[test]
    fn a_mod_that_the_player_may_lack_cannot_be_needed() {
        let result = carried(b"id = 'fox'\nname = 'Fox'\nversion = '1'\nrequires = ['wide']");
        assert!(matches!(
            result,
            Err(CarriedModificationError::Dependent { needed, .. }) if needed.as_str() == "wide"
        ));
    }
}
