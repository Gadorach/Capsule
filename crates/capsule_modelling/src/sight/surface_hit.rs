/// The triangle of a surface that is under the mouse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceHit {
    /// The surface.
    pub surface: usize,
    /// The position of the triangle among those of the surface.
    pub triangle: usize,
    /// Its distance to the start of the ray.
    pub distance: f32,
}
