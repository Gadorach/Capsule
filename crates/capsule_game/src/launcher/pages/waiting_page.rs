use egui::Vec2;

use crate::interface::InterfaceTexts;
use crate::launcher::drawing::{Brush, Side, Words};

/// Shows that the game comes.
pub fn draw_waiting(brush: Brush, texts: &InterfaceTexts) {
    let sizes = &brush.look.sizes.waiting;
    let colours = brush.look.window.colours;
    let middle = brush.window().center();
    let angle = brush.turned(0.0, -sizes.turn);
    brush.shape(&brush.look.gear, middle, sizes.size, angle, colours.orange);
    brush.write(Words {
        text: texts.interface("loading"),
        place: middle + Vec2::new(0.0, sizes.size + sizes.gap),
        side: Side::Around,
        lettering: &sizes.word,
        colour: colours.sun,
        most: brush.window().width(),
    });
}
