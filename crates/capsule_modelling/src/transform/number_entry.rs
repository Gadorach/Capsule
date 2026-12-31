/// Most figures of a number.
const LONGEST: usize = 12;

/// A number typed during a gesture.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NumberEntry {
    figures: String,
    is_negative: bool,
}

impl NumberEntry {
    /// Adds what a key writes, and tells whether it is part of a number: a figure, a point, or a sign that changes it.
    pub fn write(&mut self, letter: char) -> bool {
        match letter {
            '-' => self.is_negative = !self.is_negative,
            '.' | ',' if !self.figures.contains('.') => self.figures.push('.'),
            '0'..='9' if self.figures.len() < LONGEST => self.figures.push(letter),
            _ => return false,
        }
        true
    }

    /// Takes the last figure away, and tells whether there was something to take away.
    pub fn erase(&mut self) -> bool {
        self.figures.pop().is_some() || std::mem::take(&mut self.is_negative)
    }

    /// The number, once there is a figure.
    #[must_use]
    pub fn value(&self) -> Option<f32> {
        let value: f32 = self.figures.parse().ok()?;
        Some(if self.is_negative { -value } else { value })
    }

    /// What has been typed.
    #[must_use]
    pub fn text(&self) -> String {
        let sign = if self.is_negative { "-" } else { "" };
        format!("{sign}{}", self.figures)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_typed_and_erased() {
        let mut entry = NumberEntry::default();
        assert_eq!(entry.value(), None);
        assert!("1,5-".chars().all(|letter| entry.write(letter)));
        assert_eq!((entry.value(), entry.text()), (Some(-1.5), "-1.5".to_owned()));
        assert!(!entry.write('.') && !entry.write('x'));
        assert!(entry.erase() && entry.erase() && entry.erase());
        assert_eq!(entry.text(), "-");
        assert!(entry.erase() && !entry.erase());
    }
}
