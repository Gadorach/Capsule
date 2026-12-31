//! Triangles.

mod attribute;
mod decode;
mod face_culling;
mod geometry;
mod mesh_shapes;
mod object;
mod shape_set;
mod vertex;
mod written;

pub(crate) use decode::MeshDecoder;
pub use face_culling::FaceCulling;
pub use geometry::{CORNERS_PER_TRIANGLE, Mesh};
pub use mesh_shapes::MeshShapes;
pub(crate) use object::{encode_object, link_objects};
pub use vertex::{JOINTS_PER_VERTEX, Vertex};
pub(crate) use written::WrittenMesh;
