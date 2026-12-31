//! Reads glTF files, in one piece or in text with their data beside them.

mod checks;
mod materials;
mod movements;
mod nodes;
mod reader;
mod surfaces;

pub(crate) use reader::GltfReader;
