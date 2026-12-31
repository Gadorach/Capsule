use egui::{Color32, Pos2, Rect, Stroke, StrokeKind, Ui};
use glam::Vec2;

const FILL: Color32 = Color32::from_rgba_premultiplied(36, 36, 40, 36);
const LINE: Color32 = Color32::from_rgb(230, 230, 236);

/// A rectangle the player draws around what to select.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct BoxSelection {
    /// Where it starts.
    pub(super) start: Pos2,
}

impl BoxSelection {
    /// The rectangle once the mouse is somewhere.
    pub(super) fn area(self, end: Pos2) -> [Vec2; 2] {
        let area = Rect::from_two_pos(self.start, end);
        [area.min, area.max].map(|corner| Vec2::new(corner.x, corner.y))
    }

    /// Draws the rectangle.
    pub(super) fn draw(self, ui: &Ui, end: Pos2) {
        let area = Rect::from_two_pos(self.start, end);
        ui.painter()
            .rect(area, 0.0, FILL, Stroke::new(1.0, LINE), StrokeKind::Inside);
    }
}
