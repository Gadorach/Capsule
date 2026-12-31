use capsule_disc::archive::{AfsArchive, AfsEntry, UnnamedArchive};
use capsule_disc::image::DiscImage;

/// The disc of the player and the archives its assets come from.
#[derive(Debug)]
pub struct DiscAssets {
    /// The disc.
    pub image: DiscImage,
    /// The archives, the first one that has a file giving it and the one every language shares coming last.
    pub archives: Vec<AfsArchive>,
    /// The archives whose files have no name.
    pub unnamed_archives: Vec<UnnamedArchive>,
}

impl DiscAssets {
    /// The file the executable knows by a number, the files of the language being counted after those every language shares.
    pub(crate) fn numbered(&self, number: usize) -> Option<&AfsEntry> {
        let entries = self.archives.iter().rev().flat_map(AfsArchive::entries);
        entries.into_iter().nth(number)
    }

    /// Finds a file in the archives.
    pub(super) fn entry(&self, name: &str) -> Option<&AfsEntry> {
        let mut unnamed = self.unnamed_archives.iter();
        self.archives
            .iter()
            .find_map(|archive| archive.entry(name))
            .or_else(|| unnamed.find_map(|archive| archive.entry(name)))
    }
}
