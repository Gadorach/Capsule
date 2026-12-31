use super::indentation::{change_lines, indentation_of, touched_lines};
use super::{Selection, TextChange};

const MARK: &str = "//";

/// Makes comments of the selected lines, or lines of their comments when they all are.
#[must_use]
pub fn toggle_comment(script: &str, selection: Selection) -> TextChange {
    let touched = &script[touched_lines(script, selection)];
    let written = || touched.split('\n').filter(|line| !line.trim().is_empty());
    let are_comments = written().count() > 0 && written().all(|line| line.trim_start().starts_with(MARK));
    let level = written()
        .map(|line| indentation_of(line).len())
        .min()
        .unwrap_or_default();
    change_lines(script, selection, |line| {
        if line.trim().is_empty() {
            return line.to_owned();
        }
        if !are_comments {
            return format!("{}{MARK} {}", &line[..level], &line[level..]);
        }
        let (blanks, comment) = line.split_at(indentation_of(line).len());
        let text = comment.strip_prefix(MARK).unwrap_or(comment);
        format!("{blanks}{}", text.strip_prefix(' ').unwrap_or(text))
    })
}

#[cfg(test)]
mod tests {
    use super::super::text_change::tests::{changed, marked};
    use super::*;

    fn after(text: &str) -> String {
        let (script, selection) = marked(text);
        changed(&script, &toggle_comment(&script, selection))
    }

    #[test]
    fn lines_become_comments_and_come_back() {
        assert_eq!(after("  a|b"), "  // a|b");
        assert_eq!(after("  // a|b"), "  a|b");
        assert_eq!(after("«  a\n\n    b»"), "«  // a\n\n  //   b»");
        assert_eq!(after("«  // a\n\n  //   b»"), "«  a\n\n    b»");
        assert_eq!(after("«//a\nb»"), "«// //a\n// b»");
    }

    #[test]
    fn a_blank_line_has_nothing_to_comment() {
        assert_eq!(after("  |"), "  |");
    }
}
