//! The archive format shared by models and animations.

mod archive;
mod archive_writer;
mod public_symbol;
#[cfg(test)]
pub(crate) mod tests_support;

pub use archive::Archive;
pub(crate) use archive_writer::ArchiveWriter;
pub use public_symbol::PublicSymbol;
