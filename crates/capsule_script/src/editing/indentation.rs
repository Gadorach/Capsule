use std::ops::Range;

use super::{Selection, TextChange};
use crate::source::TextLines;

/// What each level of a script begins with.
pub const INDENTATION: &str = "    ";
const OPENING: [char; 3] = ['{', '[', '('];
const CLOSING: [char; 3] = ['}', ']', ')'];

/// Moves the selected lines to the right, or goes to the next level when nothing is selected on several lines.
#[must_use]
pub fn indent(script: &str, selection: Selection) -> TextChange {
    let lines = TextLines::new(script);
    let range = selection.range();
    if lines.line_of(range.start) == lines.line_of(range.end) {
        let start = lines.range(lines.line_of(range.start)).start;
        let column = script[start..range.start].chars().count();
        let missing = INDENTATION.len() - column % INDENTATION.len();
        return TextChange::write(range, INDENTATION[..missing].to_owned());
    }
    change_lines(script, selection, |line| {
        if line.trim().is_empty() {
            line.to_owned()
        } else {
            format!("{INDENTATION}{line}")
        }
    })
}

/// Moves the selected lines to the left.
#[must_use]
pub fn outdent(script: &str, selection: Selection) -> TextChange {
    change_lines(script, selection, |line| {
        let blanks = indentation_of(line).len().min(INDENTATION.len());
        line[blanks..].to_owned()
    })
}

/// Goes to a new line, which begins as the last one does, or one level deeper after a bracket that opens.
#[must_use]
pub fn new_line(script: &str, selection: Selection) -> TextChange {
    let range = selection.range();
    let start = script[..range.start].rfind('\n').map_or(0, |end| end + 1);
    let before = &script[start..range.start];
    let level = indentation_of(before);
    let deeper = if before.trim_end().ends_with(OPENING) {
        INDENTATION
    } else {
        ""
    };
    let text = format!("\n{level}{deeper}");
    if deeper.is_empty() || !script[range.end..].starts_with(CLOSING) {
        return TextChange::write(range, text);
    }
    // The bracket that closes has a line of its own.
    let selection = Selection::at(range.start + text.len());
    TextChange {
        range,
        text: format!("{text}\n{level}"),
        selection,
    }
}

/// The blanks a line begins with.
pub(super) fn indentation_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

/// The lines that a selection touches, the last one only when something of it is selected.
pub(super) fn touched_lines(script: &str, selection: Selection) -> Range<usize> {
    let lines = TextLines::new(script);
    let range = selection.range();
    let first = lines.line_of(range.start);
    let last = lines.line_of(range.end);
    let is_last_touched = last == first || range.end > lines.range(last).start;
    lines.range(first).start..lines.range(if is_last_touched { last } else { last - 1 }).end
}

/// Changes each of the selected lines, which stay selected.
pub(super) fn change_lines(
    script: &str,
    selection: Selection,
    change: impl FnMut(&str) -> String,
) -> TextChange {
    let range = touched_lines(script, selection);
    let lines: Vec<_> = script[range.clone()].split('\n').map(change).collect();
    let text = lines.join("\n");
    let selected = selection.range();
    let selection = if selected.is_empty() {
        // The letter that follows stays the same.
        let after = range.end - selected.end;
        Selection::at(range.start + text.len().saturating_sub(after))
    } else {
        Selection::of(range.start..range.start + text.len())
    };
    TextChange {
        range,
        text,
        selection,
    }
}

#[cfg(test)]
mod tests {
    use super::super::text_change::tests::{changed, marked};
    use super::*;

    fn after(text: &str, change: fn(&str, Selection) -> TextChange) -> String {
        let (script, selection) = marked(text);
        changed(&script, &change(&script, selection))
    }

    #[test]
    fn a_line_goes_to_the_next_level() {
        assert_eq!(after("ab|c", indent), "ab  |c");
        assert_eq!(after("    |c", indent), "        |c");
        assert_eq!(after("a «b» c", indent), "a   | c");
    }

    #[test]
    fn the_selected_lines_move_together() {
        assert_eq!(after("a\nb«b\n\ncc»c\nd", indent), "a\n«    bb\n\n    ccc»\nd");
        assert_eq!(after("«a\n»b", indent), "«    a»\nb");
        assert_eq!(after("«      a\n  b»", outdent), "«  a\nb»");
        assert_eq!(after("    ab|c", outdent), "ab|c");
        assert_eq!(after("  |  c", outdent), "|c");
    }

    #[test]
    fn a_new_line_begins_as_the_last_one() {
        assert_eq!(after("  a;| b", new_line), "  a;\n  | b");
        assert_eq!(after("  if a {|", new_line), "  if a {\n      |");
        assert_eq!(after("  if a {|}", new_line), "  if a {\n      |\n  }");
        assert_eq!(after("  |  a", new_line), "  \n  |  a");
    }
}
