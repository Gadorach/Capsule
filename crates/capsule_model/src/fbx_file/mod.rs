//! Reads FBX files, binary or in text.

mod bind_places;
mod materials;
mod movements;
mod node_holder;
mod node_place;
mod nodes;
mod numbers;
mod reader;
mod space;
mod surfaces;

pub(crate) use reader::FbxReader;
