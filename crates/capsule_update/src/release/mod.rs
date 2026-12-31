//! What a release of the game is made of.

mod file_digest;
mod packing;
mod platform_name;
mod release_error;
mod release_folder;
mod release_folder_error;
mod release_list;
mod release_plan;
mod released_file;
mod version_number;
mod whole_file;

pub use file_digest::{FileDigest, FileDigestError};
pub use packing::{PackingError, pack, unpack};
pub use platform_name::{PlatformName, PlatformNameError};
pub use release_error::ReleaseError;
pub use release_folder::ReleaseFolder;
pub use release_folder_error::ReleaseFolderError;
pub use release_list::Release;
pub use release_plan::ReleasePlan;
pub use released_file::ReleasedFile;
pub use version_number::{VersionNumber, VersionNumberError};
pub(crate) use whole_file::{digest_of, write_whole};

/// File beside the program that tells which release a copy of the game is.
pub const VERSION_FILE: &str = "version.toml";
/// Folder beside the program where the next release waits.
pub const UPDATE_FOLDER: &str = "update";
