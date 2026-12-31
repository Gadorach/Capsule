use std::ops::Range;
use std::sync::Arc;

use capsule_script::source::{WordKind, matching_pair};
use egui::text::CharIndex;
use egui::{Align2, Color32, FontId, Galley, Painter, Pos2, Rect, Shape, Stroke, pos2};

use super::CodeColours;
use crate::script_editor::document::{LineChange, ScriptDocument};

const CORNER: f32 = 2.0;
/// Height of the line under what is wrong.
const FAULT_HEIGHT: f32 = 2.0;
/// Least width of the line under what is wrong.
const FAULT_WIDTH: f32 = 8.0;
/// Room between a line and what is wrong in it.
const FAULT_GAP: f32 = 24.0;
/// Room between the number of a line and the text.
const NUMBER_GAP: f32 = 10.0;
/// Width of the mark of a line that is not the original one.
const MARK_WIDTH: f32 = 3.0;

/// What is drawn behind the text of a script.
#[derive(Debug, Clone)]
pub(super) struct CodeMarks<'a> {
    /// The script.
    pub(super) document: &'a ScriptDocument,
    /// Its text as it is drawn, a row for each line.
    pub(super) galley: Arc<Galley>,
    /// Where the text begins.
    pub(super) origin: Pos2,
    /// What is seen.
    pub(super) seen: Rect,
}

impl CodeMarks<'_> {
    /// The lines that are seen.
    pub(super) fn seen_lines(&self) -> Range<usize> {
        let rows = &self.galley.rows;
        let first = rows.partition_point(|row| self.origin.y + row.rect().bottom() < self.seen.top());
        let last = rows.partition_point(|row| self.origin.y + row.pos.y < self.seen.bottom());
        first..last
    }

    /// Where a line is, over the whole width of what is seen.
    pub(super) fn line(&self, line: usize) -> Option<Rect> {
        let row = self.galley.rows.get(line)?.rect();
        let span = [self.origin.y + row.top(), self.origin.y + row.bottom()];
        Some(Rect::from_min_max(
            pos2(self.seen.left(), span[0]),
            pos2(self.seen.right(), span[1]),
        ))
    }

    /// Where a position of the text is.
    pub(super) fn place(&self, position: usize) -> Option<Rect> {
        let (line, column) = self.document.reading.place(&self.document.text, position);
        let row = self.galley.rows.get(line)?;
        let left = self.origin.x + row.pos.x + row.x_offset(CharIndex(column));
        let rect = self.line(line)?;
        Some(rect.with_min_x(left).with_max_x(left))
    }

    /// What is behind the text: the line that is written, what is looked for and what goes together.
    pub(super) fn shapes(&self, found: &[Range<usize>]) -> Shape {
        let document = self.document;
        let selected = document.selection.range();
        let mut shapes = Vec::new();
        if selected.is_empty() {
            let line = self.line(document.reading.lines.line_of(selected.start));
            shapes.extend(line.map(|line| Shape::rect_filled(line, 0.0, CodeColours::CURRENT_LINE)));
        }
        let lines = self.seen_lines();
        let seen =
            document.reading.lines.range(lines.start).start..document.reading.lines.range(lines.end).end;
        shapes.extend(self.same_names(&seen));
        let first = found.partition_point(|place| place.end < seen.start);
        let found = found[first..].iter().take_while(|place| place.start < seen.end);
        shapes.extend(found.filter_map(|place| self.behind(place, CodeColours::FOUND)));
        let (text, words) = (&document.text, &document.reading.words);
        if let Some(pair) = matching_pair(text, words, document.selection.cursor) {
            let pair = pair
                .iter()
                .filter_map(|word| self.behind(&word.range(), CodeColours::PAIR));
            shapes.extend(pair);
        }
        shapes.extend(self.fault());
        Shape::Vec(shapes)
    }

    /// What is selected, for a text that does not have the keys.
    pub(super) fn selection(&self) -> Option<Shape> {
        let selected = self.document.selection.range();
        let is_shown = !selected.is_empty()
            && self.place(selected.start).map(|rect| rect.top())
                == self.place(selected.end).map(|rect| rect.top());
        is_shown.then(|| self.behind(&selected, CodeColours::SELECTED))?
    }

    /// Writes what is wrong at the end of its line.
    pub(super) fn write_fault(&self, painter: &Painter, size: f32) {
        let Some(fault) = &self.document.fault else {
            return;
        };
        let row = fault
            .place()
            .and_then(|step| Some((self.line(step.line)?, self.galley.rows.get(step.line)?)));
        if let Some((line, row)) = row {
            let end = pos2(self.origin.x + row.rect().right() + FAULT_GAP, line.center().y);
            let font = FontId::proportional(size);
            painter.text(end, Align2::LEFT_CENTER, &fault.message, font, CodeColours::FAULT);
        }
    }

    /// Writes the numbers of the lines, and marks those that are not the original ones.
    pub(super) fn write_numbers(&self, painter: &Painter, gutter: Rect, font: &FontId) {
        painter.rect_filled(gutter, 0.0, CodeColours::GUTTER);
        let reading = &self.document.reading;
        let current = reading.lines.line_of(self.document.selection.cursor);
        let fault = self.document.fault.as_ref().and_then(|fault| fault.place());
        for line in self.seen_lines() {
            let Some(rect) = self.line(line) else {
                continue;
            };
            let colour = if fault.is_some_and(|step| step.line == line) {
                CodeColours::FAULT
            } else if line == current {
                CodeColours::CURRENT_NUMBER
            } else {
                CodeColours::NUMBER
            };
            let place = pos2(gutter.right() - NUMBER_GAP, rect.center().y);
            painter.text(place, Align2::RIGHT_CENTER, line + 1, font.clone(), colour);
            if let Some(change) = reading.changes.get(&line) {
                let mark =
                    Rect::from_x_y_ranges(gutter.right() - MARK_WIDTH..=gutter.right(), rect.y_range());
                let is_missing = *change == LineChange::AfterRemoved;
                let mark = if is_missing {
                    mark.with_max_y(mark.top() + FAULT_HEIGHT)
                } else {
                    mark
                };
                painter.rect_filled(mark, 0.0, CodeColours::change(*change));
            }
        }
    }

    /// The names that are the one that is written, when it is somewhere else too.
    fn same_names(&self, seen: &Range<usize>) -> Vec<Shape> {
        let (text, words) = (&self.document.text, &self.document.reading.words);
        let written = self.document.reading.word_at(self.document.selection.cursor);
        let written = written
            .map(|index| words[index])
            .filter(|word| word.kind == WordKind::Name);
        let Some(written) = written else {
            return Vec::new();
        };
        let name = written.text(text);
        let first = words.partition_point(|word| word.end < seen.start);
        let same = words[first..].iter().take_while(|word| word.start < seen.end);
        let same = same.filter(|word| word.is_name(text, name) && **word != written);
        same.filter_map(|word| self.behind(&word.range(), CodeColours::SAME_NAME))
            .collect()
    }

    /// The line under what cannot be compiled.
    fn fault(&self) -> Option<Shape> {
        let document = self.document;
        let step = document.fault.as_ref()?.place()?;
        let position = document.reading.position(&document.text, step.line, step.column);
        let word = document
            .reading
            .word_at(position)
            .map(|index| document.reading.words[index]);
        let range = word.map_or(position..position, |word| word.range());
        let [start, end] = [range.start, range.end].map(|position| self.place(position));
        let (start, end) = (start?, end?);
        let width = (end.left() - start.left()).max(FAULT_WIDTH);
        let line = [start.left_bottom(), start.left_bottom() + egui::vec2(width, 0.0)];
        Some(Shape::line_segment(
            line,
            Stroke::new(FAULT_HEIGHT, CodeColours::FAULT),
        ))
    }

    /// Something behind a part of the text that is on one line.
    fn behind(&self, range: &Range<usize>, colour: Color32) -> Option<Shape> {
        let [start, end] = [range.start, range.end].map(|position| self.place(position));
        let rect = start?.with_max_x(end?.right());
        Some(Shape::rect_filled(rect, CORNER, colour))
    }
}
