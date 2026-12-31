use bytemuck::{Pod, Zeroable};

/// Red, green, blue and opacity of a shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(transparent)]
pub struct OverlayColour(pub [u8; 4]);

impl OverlayColour {
    /// Opaque white.
    pub const WHITE: Self = Self([u8::MAX; 4]);

    /// An opaque colour.
    #[must_use]
    pub const fn opaque(red: u8, green: u8, blue: u8) -> Self {
        Self([red, green, blue, u8::MAX])
    }

    /// The same colour with another opacity.
    #[must_use]
    pub const fn with_opacity(self, opacity: u8) -> Self {
        let Self([red, green, blue, _]) = self;
        Self([red, green, blue, opacity])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_opacity_changes() {
        let colour = OverlayColour::opaque(1, 2, 3);
        assert_eq!(colour.0, [1, 2, 3, 255]);
        assert_eq!(colour.with_opacity(9).0, [1, 2, 3, 9]);
    }
}
