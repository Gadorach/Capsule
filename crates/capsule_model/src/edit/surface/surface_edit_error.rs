use thiserror::Error;

/// Why changes do not fit a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum SurfaceEditError {
    /// A vertex that is changed is not in the file.
    #[error("the surface has no vertex {vertex}")]
    MissingVertex {
        /// The vertex.
        vertex: u32,
    },
    /// A vertex that another one comes from is not in the file.
    #[error("the surface {surface} has no vertex {vertex}, which another one comes from")]
    MissingSource {
        /// The surface.
        surface: u32,
        /// The vertex.
        vertex: u32,
    },
    /// A triangle that is taken away is not in the file.
    #[error("the surface has no triangle {triangle}")]
    MissingTriangle {
        /// The triangle.
        triangle: u32,
    },
    /// A face that is added has a corner that is not a vertex.
    #[error("a face is added on the vertex {corner}, which does not exist")]
    MissingCorner {
        /// The corner.
        corner: u32,
    },
}
