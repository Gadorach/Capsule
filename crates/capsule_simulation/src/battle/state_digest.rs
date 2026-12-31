use std::fmt::{self, Debug, Write};
use std::hash::{DefaultHasher, Hasher};

/// Sums up a text in a number while it is written.
#[derive(Debug, Default)]
pub(super) struct StateDigest(DefaultHasher);

impl StateDigest {
    /// The number of what the `Debug` of a value writes, which is the same for two values that are the same.
    pub(super) fn of(value: &impl Debug) -> u64 {
        let mut digest = Self::default();
        // Only a destination that is full stops a text from being written.
        let _: fmt::Result = write!(digest, "{value:?}");
        digest.0.finish()
    }
}

impl Write for StateDigest {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.write(text.as_bytes());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_smallest_difference_gives_another_number() {
        let number = 0.1_f32;
        assert_eq!(StateDigest::of(&[number, 2.0]), StateDigest::of(&[number, 2.0]));
        assert_ne!(
            StateDigest::of(&[number, 2.0]),
            StateDigest::of(&[number.next_up(), 2.0])
        );
    }
}
