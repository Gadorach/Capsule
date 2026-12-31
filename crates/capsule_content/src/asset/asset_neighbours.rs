use capsule_model::source::{NeighbourError, Neighbours};

use super::{AssetName, AssetReference, AssetSource};

/// The files beside an asset, those of the mods hiding those of the disc.
#[derive(Debug)]
pub(super) struct AssetNeighbours<'a> {
    /// Where they are.
    pub(super) assets: &'a AssetSource,
    /// The asset.
    pub(super) name: &'a AssetName,
}

impl Neighbours for AssetNeighbours<'_> {
    fn read(&self, name: &str) -> Result<Vec<u8>, NeighbourError> {
        let file = self.name.neighbour(name)?;
        Ok(self.assets.read(&AssetReference::whole(file))?)
    }
}
