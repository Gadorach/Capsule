//! What a copy of the game and the server say to each other about the releases.
//!
//! The programs that are already somewhere never learn anything else, so nothing here can change its shape.
//! A copy opens a stream for each request, and the server writes the answer on it.

mod update_request;
mod wanted_file;

pub use update_request::UpdateRequest;
pub use wanted_file::WantedFile;

/// What tells the connections for the releases from the others.
pub const UPDATE_PROTOCOL: &[u8] = b"capsule/update/1";
/// Most files of a request, the next ones being asked for afterwards.
pub const MOST_WANTED: usize = 4096;
/// Most bytes of the packed list of a release.
pub const LONGEST_PACKED_LIST: usize = 4 * 1024 * 1024;
/// Most bytes of the list of a release once it is unpacked.
pub const LONGEST_LIST: u64 = 32 * 1024 * 1024;
