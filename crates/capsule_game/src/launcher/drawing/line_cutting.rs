/// Cuts a text into lines that fit, between two words when it can be, the end being left out after the last line.
pub fn cut_lines(text: &str, rows: usize, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut rest = text.as_str();
    let mut lines = Vec::new();
    while !rest.is_empty() && lines.len() < rows {
        let ends: Vec<_> = rest
            .char_indices()
            .map(|(place, letter)| place + letter.len_utf8())
            .collect();
        // A letter that is too wide for a line has one of its own.
        let count = ends.partition_point(|&end| fits(&rest[..end])).max(1);
        let mut end = ends[count - 1];
        if !rest[end..].is_empty() && !rest[end..].starts_with(' ') {
            end = rest[..end].rfind(' ').unwrap_or(end);
        }
        lines.push(rest[..end].to_owned());
        rest = rest[end..].trim_start();
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(text: &str, rows: usize) -> Vec<String> {
        cut_lines(text, rows, |line| line.chars().count() <= 6)
    }

    #[test]
    fn words_stay_whole_when_they_can() {
        assert_eq!(cut("one two three", 5), ["one", "two", "three"]);
        assert_eq!(cut("a b c d e", 5), ["a b c", "d e"]);
        assert_eq!(cut("abcdef gh", 5), ["abcdef", "gh"]);
        assert_eq!(cut("one\n  two", 5), ["one", "two"]);
        assert!(cut("", 5).is_empty());
    }

    #[test]
    fn a_word_that_is_too_long_is_cut() {
        assert_eq!(cut("abcdefgh", 5), ["abcdef", "gh"]);
        assert_eq!(cut("ディスクのイメージ", 5), ["ディスクのイ", "メージ"]);
        assert_eq!(cut_lines("ab", 5, |_| false), ["a", "b"]);
    }

    #[test]
    fn the_end_is_left_out() {
        assert_eq!(cut("one two three", 2), ["one", "two"]);
    }
}
