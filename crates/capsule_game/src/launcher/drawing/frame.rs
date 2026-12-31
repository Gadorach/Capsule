use egui::{Pos2, Rect, Vec2};

use super::{Brush, Side, Words};

/// Margins of what is under a page: one on each side, and one between its words.
const FOOTER_MARGINS: f32 = 3.0;

/// Draws what is behind every page: a room that gets darker, and gears that turn.
pub fn draw_backdrop(brush: Brush) {
    let look = &brush.look.window;
    let window = brush.window();
    brush.fade(window, look.colours.back, look.colours.deep);
    for piece in &look.backdrop {
        let [across, up] = piece.corner;
        let corner = window.center() + Vec2::new(across, -up) * window.size() / 2.0;
        let [aside, higher] = piece.place;
        let place = corner + Vec2::new(aside, -higher);
        let ([.., lean], [.., turn]) = (piece.lean, piece.turn);
        let angle = brush.turned(lean, turn);
        brush.shape(&brush.look.gear, place, piece.size, angle, look.colours.gear);
    }
}

/// Draws what is over a page: its name with a gear beside it. Gives the room under it.
pub fn draw_header(brush: Brush, name: &str) -> Rect {
    let window = &brush.look.window;
    let header = window.header;
    let room = draw_band(brush, header.height);
    let middle = room.top() - window.panel.edge - (header.height - window.panel.edge) / 2.0;
    let radius = header.emblem.size;
    draw_emblem(brush, Pos2::new(header.margin + radius, middle), radius);
    let left = header.margin + header.title.side;
    brush.write(Words {
        text: name,
        place: Pos2::new(left, middle),
        side: Side::After,
        lettering: &brush.look.sizes.mods.title,
        colour: window.colours.sun,
        most: room.width() - left - header.margin,
    });
    room
}

/// Draws what is under a page, and gives the room over it.
pub fn draw_footer(brush: Brush, room: Rect) -> Rect {
    let (room, band) = room.split_top_bottom_at_y(room.bottom() - brush.look.sizes.footer.height);
    brush.fill(band, 0.0, brush.look.window.colours.rule);
    room
}

/// Writes some words in the lower left corner of the window, and others in the lower right one.
pub fn draw_corners(brush: Brush, [left, right]: [&str; 2]) {
    let footer = &brush.look.sizes.footer;
    let colours = brush.look.window.colours;
    let window = brush.window();
    let middle = window.bottom() - footer.height / 2.0;
    let words = Words {
        text: right,
        place: Pos2::new(window.right() - footer.margin, middle),
        side: Side::Before,
        lettering: &footer.word,
        colour: colours.light,
        most: window.width() / 2.0,
    };
    let width = brush.write(words);
    brush.write(Words {
        text: left,
        place: Pos2::new(footer.margin, middle),
        side: Side::After,
        most: window.width() - width - footer.margin * FOOTER_MARGINS,
        ..words
    });
}

/// Draws a dark band over a page, and gives the room under it.
fn draw_band(brush: Brush, height: f32) -> Rect {
    let look = &brush.look.window;
    let (band, room) = brush.window().split_top_bottom_at_y(height);
    let (band, line) = band.split_top_bottom_at_y(height - look.panel.edge);
    brush.fill(band, 0.0, look.colours.rule);
    brush.fill(line, 0.0, look.colours.edge);
    room
}

fn draw_emblem(brush: Brush, place: Pos2, radius: f32) {
    let look = &brush.look.window;
    let [.., turn] = look.header.emblem.turn;
    let angle = brush.turned(0.0, turn);
    brush.shape(&brush.look.gear, place, radius, angle, look.colours.orange);
}
