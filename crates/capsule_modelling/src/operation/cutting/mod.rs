//! Operations that cut faces into smaller ones, or put them together again.

mod cut_faces;
mod join_triangles;
mod loop_cut;
mod subdivide;
mod triangulate;

pub use join_triangles::JoinTriangles;
pub use loop_cut::LoopCut;
pub use subdivide::Subdivide;
pub use triangulate::Triangulate;
