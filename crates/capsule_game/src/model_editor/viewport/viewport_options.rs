use super::Shading;

/// What the view shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewportOptions {
    /// How the surfaces are drawn.
    pub shading: Shading,
    /// Whether the edges are drawn over the surfaces.
    pub shows_wire: bool,
    /// Whether the bones are drawn.
    pub shows_bones: bool,
    /// Whether the floor is drawn.
    pub shows_floor: bool,
    /// Whether the geometry shows how much a joint carries it.
    pub shows_weights: bool,
    /// Whether the image of the faces that are selected is shown.
    pub shows_image: bool,
}

impl Default for ViewportOptions {
    fn default() -> Self {
        Self {
            shading: Shading::default(),
            shows_wire: false,
            shows_bones: false,
            shows_floor: true,
            shows_weights: false,
            shows_image: false,
        }
    }
}
