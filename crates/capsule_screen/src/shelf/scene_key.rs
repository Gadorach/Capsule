use capsule_content::asset::AssetReference;

use crate::board::ModelSource;

/// What tells the scenes of a shelf from one another.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum SceneKey {
    /// A file as it is.
    File(AssetReference),
    /// The whole model of a file, at rest.
    Model(AssetReference),
    /// A piece made from those of the files.
    Made(ModelSource),
}
