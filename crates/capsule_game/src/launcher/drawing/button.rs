use egui::{Rect, Vec2};

use super::{Brush, Side, Words};
use crate::launcher::look::Lettering;

/// How a button is.
#[derive(Debug, Clone, Copy)]
pub struct ButtonState {
    /// Whether the player is on it, which the line around it tells.
    pub is_chosen: bool,
    /// Whether it does anything, without which it is grey.
    pub is_usable: bool,
}

/// Draws a button that stands out.
pub fn draw_button(brush: Brush, area: Rect, text: &str, lettering: &Lettering, state: ButtonState) {
    let sizes = brush.look.sizes.button;
    let colours = brush.look.window.colours;
    let foot = area.translate(Vec2::new(0.0, sizes.depth));
    let line = if state.is_chosen {
        colours.light
    } else {
        colours.ink
    };
    let [front, side, words] = if state.is_usable {
        [colours.leaf, colours.moss, colours.light]
    } else {
        [colours.faint, colours.rule, colours.dim]
    };
    brush.fill_round(area.union(foot).expand(sizes.outline), line);
    brush.fill_round(foot, side);
    brush.fill_round(area, front);
    brush.write(Words {
        text,
        place: area.center(),
        side: Side::Around,
        lettering,
        colour: words,
        most: area.width() - area.height(),
    });
}
