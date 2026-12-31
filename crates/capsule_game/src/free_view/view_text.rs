use egui::{Align2, Color32, FontId, Rect, Ui, vec2};

const MARGIN: f32 = 12.0;
const TEXT_SIZE: f32 = 14.0;
const TEXT: Color32 = Color32::from_rgb(236, 238, 244);
const REFUSAL: Color32 = Color32::from_rgb(255, 150, 110);
const BACKGROUND: Color32 = Color32::from_black_alpha(150);
const PADDING: egui::Vec2 = vec2(8.0, 4.0);
const CORNER: f32 = 4.0;

/// What is written over a view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewText<'a> {
    /// How what is being done goes.
    Status(&'a str),
    /// Why something could not be done.
    Refusal(&'a str),
}

/// Writes something at the bottom of a view, which takes some space of the window.
pub fn show_view_text(ui: &Ui, rect: Rect, text: ViewText) {
    let (text, colour) = match text {
        ViewText::Status(text) => (text, TEXT),
        ViewText::Refusal(text) => (text, REFUSAL),
    };
    let place = rect.center_bottom() - vec2(0.0, MARGIN);
    let painter = ui.painter();
    let width = rect.width() - (MARGIN + PADDING.x) * 2.0;
    let layout = painter.layout(text.to_owned(), FontId::proportional(TEXT_SIZE), colour, width);
    let area = Align2::CENTER_BOTTOM.anchor_size(place, layout.size() + PADDING * 2.0);
    painter.rect_filled(area, CORNER, BACKGROUND);
    painter.galley(area.min + PADDING, layout, colour);
}
