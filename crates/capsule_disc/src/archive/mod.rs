//! AFS archives, which hold every model, sound and text of the game.

mod afs_archive;
mod afs_archive_error;
mod afs_entry;
mod afs_table;
mod unnamed_archive;

pub use afs_archive::AfsArchive;
pub use afs_archive_error::AfsArchiveError;
pub use afs_entry::AfsEntry;
pub use unnamed_archive::UnnamedArchive;
