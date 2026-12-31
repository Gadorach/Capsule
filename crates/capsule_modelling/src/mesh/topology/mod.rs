//! How the vertices, the edges and the faces follow one another.

mod edge_chain;
mod edge_loop;
mod edge_ring;
mod face_groups;
mod linked;

pub use edge_chain::EdgeChain;
pub use edge_loop::edge_loop;
pub use edge_ring::EdgeRing;
pub use face_groups::face_groups;
pub use linked::linked_vertices;
