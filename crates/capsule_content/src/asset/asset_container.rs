use capsule_disc::container::PzzContainer;

use super::{AssetError, AssetName, AssetOrigin};

/// A file that contains other files.
#[derive(Debug, Clone)]
pub struct AssetContainer {
    name: AssetName,
    origin: AssetOrigin,
    container: PzzContainer,
}

impl AssetContainer {
    /// Reads the table of a container.
    ///
    /// # Errors
    /// Fails when the file is damaged.
    pub(super) fn parse(name: AssetName, origin: AssetOrigin, file: Vec<u8>) -> Result<Self, AssetError> {
        match PzzContainer::parse(file) {
            Ok(container) => Ok(Self {
                name,
                origin,
                container,
            }),
            Err(source) => Err(AssetError::Container { name, origin, source }),
        }
    }

    /// Whether the container has a file at a position.
    #[must_use]
    pub fn contains(&self, entry: usize) -> bool {
        self.container.contains(entry)
    }

    /// Reads the file at a position.
    ///
    /// # Errors
    /// Fails when the position is empty or the file is damaged.
    pub fn read(&self, entry: usize) -> Result<Vec<u8>, AssetError> {
        let content = self
            .container
            .file(entry)
            .map_err(|source| AssetError::Container {
                name: self.name.clone(),
                origin: self.origin.clone(),
                source,
            })?;
        Ok(content.into_owned())
    }
}
