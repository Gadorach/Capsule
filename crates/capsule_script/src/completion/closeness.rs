/// How close a text is to what is already written, the closest one being the least.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Closeness {
    /// It is what is written.
    Same,
    /// It begins with it, in another case or not.
    Beginning {
        /// Whether some letters have another case.
        has_other_case: bool,
    },
    /// It has it somewhere, in another case or not.
    Inside {
        /// Whether some letters have another case.
        has_other_case: bool,
    },
    /// It has the same letters in the same order, with others between them.
    Scattered {
        /// Position of the last one.
        last: usize,
    },
}

impl Closeness {
    /// Compares a text with what is written, nothing being told when it does not have its letters.
    pub(super) fn of(text: &str, written: &str) -> Option<Self> {
        if text == written {
            return Some(Self::Same);
        }
        let [low, wanted] = [text, written].map(str::to_lowercase);
        let has_other_case = !text.contains(written);
        match low.find(&wanted) {
            Some(0) => return Some(Self::Beginning { has_other_case }),
            Some(_) => return Some(Self::Inside { has_other_case }),
            None => {}
        }
        let mut letters = low.char_indices();
        let mut last = 0;
        for wanted in wanted.chars() {
            last = letters.find(|&(_, letter)| letter == wanted)?.0;
        }
        Some(Self::Scattered { last })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closest_texts_come_first() {
        let known = ["la", "layer", "Last", "player", "last_year", "local_area"];
        let mut sorted = known;
        sorted.sort_by_key(|text| Closeness::of(text, "la"));
        assert_eq!(
            sorted,
            ["la", "layer", "last_year", "Last", "player", "local_area"]
        );
        assert_eq!(Closeness::of("other", "la"), None);
        assert_eq!(
            Closeness::of("camera_frame", "cfr"),
            Some(Closeness::Scattered { last: 8 })
        );
    }
}
