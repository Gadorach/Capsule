use egui::Rangef;

use super::sheet_span::SheetSpan;

/// Where each frame is on the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SheetScale {
    /// The frames that are seen.
    pub(super) span: SheetSpan,
    /// Where they are, in points.
    pub(super) range: Rangef,
}

impl SheetScale {
    /// Points between two frames.
    pub(super) fn step(&self) -> f32 {
        self.range.span().max(1.0) / self.span.count
    }

    /// Where a frame is.
    pub(super) fn place(&self, frame: f32) -> f32 {
        self.range.min + (frame - self.span.first) * self.step()
    }

    /// The frame that is somewhere.
    pub(super) fn frame(&self, place: f32) -> f32 {
        self.span.first + (place - self.range.min) / self.step()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_found_from_its_place() {
        let scale = SheetScale {
            span: SheetSpan {
                first: 10.0,
                count: 20.0,
            },
            range: Rangef::new(100.0, 300.0),
        };
        assert_eq!(scale.place(15.0), 150.0);
        assert_eq!(scale.frame(150.0), 15.0);
    }
}
