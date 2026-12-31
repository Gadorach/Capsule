use super::AssetOrigin;
use crate::folder::ContentFolder;

/// Files that hide those of the disc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetFolder {
    /// Whose files they are.
    pub owner: AssetOrigin,
    /// Where they are.
    pub folder: ContentFolder,
}
