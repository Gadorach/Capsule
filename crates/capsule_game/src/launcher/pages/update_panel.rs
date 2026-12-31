use capsule_update::link::{UpdateNews, UpdateStep};
use egui::{Pos2, Rect, Vec2};

use crate::interface::InterfaceTexts;
use crate::launcher::drawing::{Brush, Side, Words, draw_panel};

/// What the size of a version replaces in a text.
const SIZE_MARK: &str = "{size}";
const BYTES_PER_MEGABYTE: u64 = 1_000_000;
/// Where the words are, and what is under them, as shares of the height.
const LINES: [f32; 2] = [0.27, 0.66];
/// Share of the width that the number has when something else is told beside it.
const NUMBER_SHARE: f32 = 0.62;
/// Hundredths of the whole.
const WHOLE_PERCENTAGE: u64 = 100;

/// Tells of the next version, and gives where its button goes.
pub fn draw_update(brush: Brush, area: Rect, news: &UpdateNews, texts: &InterfaceTexts) -> Rect {
    let sizes = &brush.look.sizes.update;
    let colours = brush.look.window.colours;
    draw_panel(brush, area);
    let inside = area.shrink2(Vec2::new(sizes.inside + brush.look.window.panel.screw, 0.0));
    let number = format!("{} {}", texts.interface("update"), news.number.short());
    let progress = match news.step {
        UpdateStep::Downloading { received, size } => Some((received, size)),
        UpdateStep::Placing | UpdateStep::Placed(_) => Some((1, 1)),
        UpdateStep::Offered { .. } | UpdateStep::Ready => None,
    };
    let [first, second] = LINES.map(|share| inside.top() + inside.height() * share);
    let note = progress.map_or_else(
        || note(news, texts),
        |(received, size)| format!("{} %", received.min(size) * WHOLE_PERCENTAGE / size.max(1)),
    );
    let words = Words {
        text: &number,
        place: Pos2::new(inside.left(), first),
        side: Side::After,
        lettering: &sizes.word,
        colour: colours.sun,
        most: if note.is_empty() {
            inside.width()
        } else {
            inside.width() * NUMBER_SHARE
        },
    };
    let width = brush.write(words);
    brush.write(Words {
        text: &note,
        place: Pos2::new(inside.right(), first),
        side: Side::Before,
        lettering: &sizes.note,
        colour: if news.has_failed {
            colours.orange
        } else {
            colours.light
        },
        most: inside.width() - width - sizes.inside,
    });
    let under = Pos2::new(inside.center().x, second);
    let room = |height: f32| Rect::from_center_size(under, Vec2::new(inside.width(), height));
    if let Some((received, size)) = progress {
        let bar = room(sizes.bar.height);
        brush.fill_round(bar, colours.well);
        let share = received.min(size) as f32 / size.max(1) as f32;
        // What is less wide than high would not be round.
        let filled = bar.height() + (bar.width() - bar.height()) * share;
        brush.fill_round(bar.with_max_x(bar.left() + filled), colours.sun);
    }
    room(sizes.button.height)
}

/// What is beside the number of a version that waits for the player.
fn note(news: &UpdateNews, texts: &InterfaceTexts) -> String {
    match news.step {
        _ if news.has_failed => texts.interface("update_failed").to_owned(),
        UpdateStep::Offered { size } => {
            let size = size.div_ceil(BYTES_PER_MEGABYTE).to_string();
            texts.interface("megabytes").replace(SIZE_MARK, &size)
        }
        _ => String::new(),
    }
}
