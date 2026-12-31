use glam::Affine2;

use crate::texture::TextureWrap;

/// A picture on a surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ExchangeLayer {
    /// The picture, by position in the file.
    pub(crate) picture: usize,
    /// Behaviour outside the picture, horizontally and vertically.
    pub(crate) wrap: [TextureWrap; 2],
    /// Placement applied to the coordinates of the surface, which go down.
    pub(crate) placement: Affine2,
}
