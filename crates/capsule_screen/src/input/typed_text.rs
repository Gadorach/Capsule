/// What the player writes with a keyboard, as long as the screen lets them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TypedText {
    /// Whether the letters of the keyboard are for the screen, instead of being the buttons that some of them stand for.
    pub is_open: bool,
    /// What has been written since the last tick.
    waiting: String,
    /// What the script reads during this tick.
    read: String,
}

impl TypedText {
    /// Stands for the key that erases a letter.
    pub const ERASE: char = '\u{8}';
    /// Stands for the key that ends what is written.
    pub const END: char = '\n';

    /// Adds what the player writes.
    pub fn write(&mut self, text: &str) {
        if self.is_open {
            self.waiting.push_str(text);
        }
    }

    /// Lets the script read what has been written since the last tick.
    pub(crate) fn advance(&mut self) {
        self.read = std::mem::take(&mut self.waiting);
    }

    /// What has been written since the last tick.
    pub(crate) fn text(&self) -> &str {
        &self.read
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_is_read_once() {
        let mut typed = TypedText::default();
        typed.write("lost");
        typed.is_open = true;
        typed.write("ab");
        typed.write("c");
        assert_eq!(typed.text(), "");
        typed.advance();
        assert_eq!(typed.text(), "abc");
        typed.advance();
        assert_eq!(typed.text(), "");
    }
}
