use capsule_model::text::MarkedText;

/// What a text says, on a single line and without the marks of its colours.
pub fn on_one_line(text: &str) -> String {
    MarkedText::read(text).on_one_line().plain().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_follow_each_other() {
        assert_eq!(
            on_one_line("Well...\n   {colour 21}a borg{colour}!\n\n"),
            "Well... a borg!"
        );
        assert_eq!(on_one_line(""), "");
    }
}
