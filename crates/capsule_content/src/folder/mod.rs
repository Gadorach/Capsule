//! Folders of files, on the disk or only in memory.

mod content_file;
mod content_folder;
mod memory_folder;

pub use content_file::ContentFile;
pub use content_folder::ContentFolder;
pub use memory_folder::MemoryFolder;
