use egui::{Rect, Vec2};

use crate::launcher::drawing::{Brush, Paragraph, Side, Words};

/// How high the box of a refusal is.
pub fn refusal_height(brush: Brush, width: f32, [_, detail]: [&str; 2]) -> f32 {
    let sizes = &brush.look.sizes.refusal;
    let count = brush.cut(told(brush, width, detail)).len();
    brush.height(&sizes.word) + sizes.inside * 2.0 + count as f32 * step(brush)
}

/// Tells why a disc cannot be used: the reason, and what it is about.
pub fn draw_refusal(brush: Brush, area: Rect, [reason, detail]: [&str; 2]) {
    let sizes = &brush.look.sizes.refusal;
    let colours = brush.look.window.colours;
    let foot = area.translate(Vec2::new(0.0, sizes.depth));
    brush.fill(foot, sizes.round, colours.rule);
    brush.fill(area, sizes.round, colours.paper);
    let words = Words {
        text: reason,
        place: area.center_top() + Vec2::new(0.0, sizes.inside + brush.height(&sizes.word) / 2.0),
        side: Side::Around,
        lettering: &sizes.word,
        colour: colours.ink,
        most: area.width() - sizes.inside * 2.0,
    };
    brush.write(words);
    let lines = brush.cut(told(brush, area.width(), detail));
    for (row, line) in lines.iter().rev().enumerate() {
        let up = sizes.inside + brush.height(&sizes.detail) / 2.0 + row as f32 * step(brush);
        brush.write_exactly(Words {
            text: line,
            place: area.center_bottom() - Vec2::new(0.0, up),
            lettering: &sizes.detail,
            ..words
        });
    }
}

fn told<'a>(brush: Brush<'a>, width: f32, text: &'a str) -> Paragraph<'a> {
    let sizes = &brush.look.sizes.refusal;
    Paragraph {
        text,
        lettering: &sizes.detail,
        width: width - sizes.inside * 2.0,
        rows: sizes.rows,
    }
}

/// Height of a line of the detail.
fn step(brush: Brush) -> f32 {
    let sizes = &brush.look.sizes.refusal;
    brush.height(&sizes.detail) * sizes.line
}
