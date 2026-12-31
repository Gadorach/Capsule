//! The geometry being edited: faces with any number of corners, which share their vertices.

mod edit_mesh;
pub mod element;
pub mod exchange;
pub mod selection;
#[cfg(test)]
pub(crate) mod testing;
pub mod topology;

pub use edit_mesh::EditMesh;
