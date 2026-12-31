//! What can be done to the geometry that is selected.

pub mod adding;
pub mod building;
pub mod cutting;
pub mod dressing;
pub mod facing;
mod mesh_operation;
mod move_vertices;
mod operation_refusal;
pub mod removing;
mod support;

pub use mesh_operation::MeshOperation;
pub use move_vertices::MoveVertices;
pub use operation_refusal::OperationRefusal;
pub(crate) use support::split_off;
