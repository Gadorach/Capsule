use std::iter;
use std::ops::Range;

use super::TextMark;

/// A text whose letters have colours, without the marks that give them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MarkedText {
    plain: String,
    /// The colour of each letter in the palette, or nothing for the usual one of the text.
    colours: Vec<Option<usize>>,
}

impl MarkedText {
    /// Reads a text with its marks.
    #[must_use]
    pub fn read(written: &str) -> Self {
        let mut text = Self::default();
        let mut colour = None;
        let mut rest = written;
        while let Some(letter) = rest.chars().next() {
            if let Some((TextMark::Colour(next), length)) = TextMark::first(rest) {
                colour = next;
                rest = &rest[length..];
            } else {
                text.push(letter, colour);
                rest = &rest[letter.len_utf8()..];
            }
        }
        text
    }

    fn push(&mut self, letter: char, colour: Option<usize>) {
        self.plain.push(letter);
        self.colours.push(colour);
    }

    /// Writes the text with its marks.
    #[must_use]
    pub fn write(&self) -> String {
        let mut written = String::with_capacity(self.plain.len());
        let mut colour = None;
        let mut rest = self.plain.as_str();
        let mut colours = self.colours.iter().copied();
        while let Some(letter) = rest.chars().next() {
            // A variable is a single thing, whose colour is the one of its first letter.
            let length = TextMark::first(rest).map_or(letter.len_utf8(), |(_, length)| length);
            let (taken, after) = rest.split_at(length);
            let own = colours.next().flatten();
            if own != colour {
                written.push_str(&TextMark::Colour(own).to_string());
                colour = own;
            }
            written.push_str(taken);
            for _ in taken.chars().skip(1) {
                colours.next();
            }
            rest = after;
        }
        written
    }

    /// What is read.
    #[must_use]
    pub fn plain(&self) -> &str {
        &self.plain
    }

    /// The text on a single line, without the blanks around its lines.
    #[must_use]
    pub fn on_one_line(&self) -> Self {
        let mut line = Self::default();
        let mut blank = None;
        for (letter, &colour) in self.plain.chars().zip(&self.colours) {
            if letter.is_whitespace() {
                blank = blank.or(Some(colour)).filter(|_| !line.plain.is_empty());
                continue;
            }
            if let Some(colour) = blank.take() {
                line.push(' ', colour);
            }
            line.push(letter, colour);
        }
        line
    }

    /// The first letters of the text, ended by a sign when there are more of them.
    #[must_use]
    pub fn shortened(&self, most: usize, sign: char) -> Self {
        if self.colours.len() <= most {
            return self.clone();
        }
        let letters = self.plain.chars().take(most).collect::<String>();
        let plain = letters.trim_end().to_owned();
        let mut start = Self {
            colours: self.colours[..plain.chars().count()].to_vec(),
            plain,
        };
        start.push(sign, None);
        start
    }

    /// Whether some letters have a colour of their own.
    #[must_use]
    pub fn is_coloured(&self) -> bool {
        self.colours.iter().any(Option::is_some)
    }

    /// The parts of what is read that have the same colour, in bytes.
    pub fn parts(&self) -> impl Iterator<Item = (Range<usize>, Option<usize>)> {
        let mut letters = self.plain.char_indices().zip(&self.colours).peekable();
        iter::from_fn(move || {
            let ((start, _), &colour) = letters.next()?;
            while letters.next_if(|(_, next)| **next == colour).is_some() {}
            let end = letters.peek().map_or(self.plain.len(), |((next, _), _)| *next);
            Some((start..end, colour))
        })
    }

    /// Follows what the player has changed in the text: the letters that are left keep their colours.
    ///
    /// New ones take the colour of those they replace, or else of the one before them.
    pub fn follow(&mut self, changed: String) {
        let same = |(old, new): &(char, char)| old == new;
        let before = self.plain.chars().zip(changed.chars()).take_while(same).count();
        let [old, new] = [self.colours.len(), changed.chars().count()];
        let shortest = old.min(new) - before;
        let ends = self.plain.chars().rev().zip(changed.chars().rev());
        let after = ends.take(shortest).take_while(same).count();
        let replaced = before..old - after;
        let model = if replaced.is_empty() {
            before.saturating_sub(1)
        } else {
            before
        };
        let colour = self.colours.get(model).copied().flatten();
        let added = iter::repeat_n(colour, new - after - before);
        self.colours.splice(replaced, added);
        self.plain = changed;
    }

    /// Gives a colour to some letters, counted from the first one.
    pub fn paint(&mut self, letters: Range<usize>, colour: Option<usize>) {
        let count = self.colours.len();
        for own in &mut self.colours[letters.start.min(count)..letters.end.min(count)] {
            *own = colour;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMED: &str = "Je m'appelle {colour 21}G Rouge{colour} !";

    fn followed(changed: &str) -> String {
        let mut text = MarkedText::read(NAMED);
        text.follow(changed.to_owned());
        assert_eq!(text.plain(), changed);
        text.write()
    }

    #[test]
    fn a_text_is_written_as_it_was_read() {
        for written in ["", "plain", NAMED, "{colour 3}é{colour 4}{0}{colour}\nend"] {
            assert_eq!(MarkedText::read(written).write(), written);
        }
        assert_eq!(MarkedText::read(NAMED).plain(), "Je m'appelle G Rouge !");
        // What changes no letter goes away.
        assert_eq!(
            MarkedText::read("a{colour 1}{colour 2}b{colour}").write(),
            "a{colour 2}b"
        );
    }

    #[test]
    fn a_changed_word_keeps_its_colour() {
        assert_eq!(
            followed("Je m'appelle G Bleu !"),
            "Je m'appelle {colour 21}G Bleu{colour} !"
        );
        assert_eq!(
            followed("Je suis G Rouge !"),
            "Je suis {colour 21}G Rouge{colour} !"
        );
        assert_eq!(
            followed("Je m'appelle Tom !"),
            "Je m'appelle {colour 21}Tom{colour} !"
        );
        assert_eq!(
            followed("Je m'appelle G Rouges !"),
            "Je m'appelle {colour 21}G Rouges{colour} !"
        );
        assert_eq!(followed("Je m'appelle  !"), "Je m'appelle  !");
        assert_eq!(followed(""), "");
    }

    #[test]
    fn letters_added_among_the_same_ones_are_all_there() {
        let mut text = MarkedText::read("{colour 1}aa{colour}b");
        text.follow("aaab".to_owned());
        assert_eq!(text.write(), "{colour 1}aaa{colour}b");
        text.follow("ab".to_owned());
        assert_eq!(text.write(), "{colour 1}a{colour}b");
        let mut text = MarkedText::default();
        text.follow("new".to_owned());
        assert_eq!(text.write(), "new");
    }

    #[test]
    fn some_letters_are_painted() {
        let mut text = MarkedText::read("Je suis {0} !");
        text.paint(3..7, Some(2));
        assert_eq!(text.write(), "Je {colour 2}suis{colour} {0} !");
        // A part of a variable has no colour of its own.
        text.paint(9..200, Some(4));
        assert_eq!(text.write(), "Je {colour 2}suis{colour} {0}{colour 4} !");
        text.paint(0..200, None);
        assert!(!text.is_coloured());
    }

    #[test]
    fn a_long_text_is_shown_on_a_short_line() {
        let text = MarkedText::read(" Je suis\n  {colour 21}G  Rouge{colour} !\n\n");
        assert_eq!(text.on_one_line().write(), "Je suis {colour 21}G Rouge{colour} !");
        assert_eq!(
            text.on_one_line().shortened(10, '\u{2026}').write(),
            "Je suis {colour 21}G{colour}\u{2026}"
        );
        assert_eq!(text.on_one_line().shortened(17, '\u{2026}'), text.on_one_line());
        assert_eq!(MarkedText::read(" \n").on_one_line(), MarkedText::default());
    }

    #[test]
    fn the_parts_follow_each_other() {
        let text = MarkedText::read("é{colour 1}ab{colour}c");
        let parts: Vec<_> = text.parts().collect();
        assert_eq!(parts, [(0..2, None), (2..4, Some(1)), (4..5, None)]);
        assert_eq!(MarkedText::default().parts().count(), 0);
    }
}
