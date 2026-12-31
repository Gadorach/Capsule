use egui::{Align2, FontId, Painter, Rect, Stroke, pos2};

use super::sheet_colours::{MARK, NUMBER};
use super::sheet_scale::SheetScale;

/// Height of the numbers.
pub(super) const RULER_HEIGHT: f32 = 18.0;
const NUMBER_SIZE: f32 = 10.0;
/// Least space between two numbers.
const NUMBER_SPACE: f32 = 46.0;
/// Frames between two numbers, the first one that leaves enough space being taken.
const NUMBER_STEPS: [f32; 9] = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0];

/// Draws the numbers of the frames at the top of a place, and a line under each one.
pub(super) fn draw_ruler(painter: &Painter, rect: Rect, scale: &SheetScale) {
    let mut steps = NUMBER_STEPS.into_iter();
    let step = steps.find(|step| scale.step() * step >= NUMBER_SPACE);
    let step = step.unwrap_or(scale.span.count);
    let first = (scale.span.first / step).ceil().max(0.0) as u32;
    let last = ((scale.span.first + scale.span.count) / step).floor().max(0.0) as u32;
    for number in first..=last {
        let frame = number as f32 * step;
        let x = scale.place(frame);
        let line = [pos2(x, rect.top() + RULER_HEIGHT), pos2(x, rect.bottom())];
        painter.line_segment(line, Stroke::new(1.0, MARK));
        let font = FontId::proportional(NUMBER_SIZE);
        let place = pos2(x, rect.top() + RULER_HEIGHT / 2.0);
        painter.text(place, Align2::CENTER_CENTER, frame, font, NUMBER);
    }
}
