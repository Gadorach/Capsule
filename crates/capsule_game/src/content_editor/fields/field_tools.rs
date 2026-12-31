use egui::{Button, Sense, Ui, vec2};

use crate::panel_look::{Icon, shown_colour};

/// Width of what names a field.
pub const LABEL_WIDTH: f32 = 150.0;

/// Sign of the button that takes something away.
pub const REMOVE: &str = "\u{d7}";
/// Sign of the button that makes a copy.
pub const COPY: &str = "\u{29c9}";

const COLOUR_SIZE: f32 = 12.0;
const COLOUR_ROUNDING: f32 = 2.0;

/// Shows a colour, from its red, its green and its blue up to 1.
pub fn show_colour(ui: &mut Ui, colour: [f32; 3]) {
    let (rect, _) = ui.allocate_exact_size(vec2(COLOUR_SIZE, COLOUR_SIZE), Sense::hover());
    ui.painter()
        .rect_filled(rect, COLOUR_ROUNDING, shown_colour(colour));
}

/// A button that only has a sign, and tells whether it is pressed.
pub fn small_button(ui: &mut Ui, sign: &str, hint: &str) -> bool {
    ui.add(Button::new(sign).small().frame(false))
        .on_hover_text(hint)
        .clicked()
}

/// A button that only has an icon, and tells whether it is pressed.
pub fn small_icon(ui: &mut Ui, icon: Icon, hint: &str) -> bool {
    icon.bare(ui).on_hover_text(hint).clicked()
}
