use super::{OverlayCorner, OverlayDepth, OverlayLine, OverlayPoint};

/// Shapes drawn over a scene: its sheets first, then its lines, then its points.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OverlayLayer {
    /// What the surfaces of the scene do to it.
    pub depth: OverlayDepth,
    /// Corners of its triangles, three by three, both sides of them being seen.
    pub sheets: Vec<OverlayCorner>,
    /// Its lines.
    pub lines: Vec<OverlayLine>,
    /// Its points.
    pub points: Vec<OverlayPoint>,
}

impl OverlayLayer {
    /// A layer without anything yet.
    #[must_use]
    pub fn new(depth: OverlayDepth) -> Self {
        Self {
            depth,
            ..Self::default()
        }
    }

    /// Whether it has nothing to draw.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.sheets.is_empty() && self.lines.is_empty() && self.points.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::overlay::OverlayColour;

    #[test]
    fn a_layer_is_empty_until_it_has_a_shape() {
        let mut layer = OverlayLayer::new(OverlayDepth::Seen);
        assert!(layer.is_empty());
        layer.points.push(OverlayPoint {
            place: Vec3::ZERO,
            size: 4.0,
            colour: OverlayColour::WHITE,
        });
        assert!(!layer.is_empty());
        assert_eq!(layer.depth, OverlayDepth::Seen);
    }
}
