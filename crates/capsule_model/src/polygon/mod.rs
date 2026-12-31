//! Faces with any number of corners: where they look, and the triangles they are drawn with.

mod face_triangles;
#[expect(clippy::module_inception, reason = "the type the module is about")]
mod polygon;
mod polygon_sample;

pub use face_triangles::face_triangles;
pub use polygon::Polygon;
pub use polygon_sample::PolygonSample;
