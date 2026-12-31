use capsule_model::material::{AlphaCombine, ColourCombine, TextureLayer};
use capsule_model::texture::TextureWrap;

/// How a surface shows a picture, which tells what its edges are next to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PictureUse {
    /// What is beyond its edges, horizontally and vertically.
    pub(super) wrap: [TextureWrap; 2],
    /// Whether its alpha hides some of its colours.
    pub(crate) has_holes: bool,
}

impl From<&TextureLayer> for PictureUse {
    fn from(layer: &TextureLayer) -> Self {
        let reads_alpha = layer.alpha != AlphaCombine::Keep || layer.colour == ColourCombine::AlphaMask;
        Self {
            wrap: layer.wrap,
            has_holes: reads_alpha && layer.recolouring.is_none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_has_holes_where_its_alpha_is_used() {
        let shown = TextureLayer::showing(0);
        assert!(PictureUse::from(&shown).has_holes);
        let plain = TextureLayer {
            alpha: AlphaCombine::Keep,
            ..shown.clone()
        };
        assert!(!PictureUse::from(&plain).has_holes);
        let masked = TextureLayer {
            colour: ColourCombine::AlphaMask,
            ..plain
        };
        assert!(PictureUse::from(&masked).has_holes);
    }
}
