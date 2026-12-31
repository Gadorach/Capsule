use std::collections::BTreeMap;

use similar::{DiffOp, TextDiff};

use super::LineChange;

/// The lines that are not those of the original script, by their numbers from 0.
pub(super) fn changed_lines(original: &str, script: &str) -> BTreeMap<usize, LineChange> {
    let mut changes = BTreeMap::new();
    if original == script {
        return changes;
    }
    for operation in TextDiff::from_lines(original, script).ops() {
        let (start, count, change) = match *operation {
            DiffOp::Equal { .. } => continue,
            DiffOp::Delete { new_index, .. } => (new_index, 1, LineChange::AfterRemoved),
            DiffOp::Insert {
                new_index, new_len, ..
            } => (new_index, new_len, LineChange::Added),
            DiffOp::Replace {
                new_index, new_len, ..
            } => (new_index, new_len, LineChange::Changed),
        };
        changes.extend((start..start + count).map(|line| (line, change)));
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_that_is_not_the_original_one_is_told() {
        let changes = changed_lines("a\nb\nc\nd\ne\n", "a\nB\nc\nnew\nd\n");
        let expected = [
            (1, LineChange::Changed),
            (3, LineChange::Added),
            (5, LineChange::AfterRemoved),
        ];
        assert_eq!(changes, expected.into());
        assert!(changed_lines("a\n", "a\n").is_empty());
    }
}
