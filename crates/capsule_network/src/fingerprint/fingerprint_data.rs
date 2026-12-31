use serde::{Deserialize, Serialize};

use super::{Difference, Label};

/// What a game is made of, as far as what happens in it goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fingerprint {
    /// Version of the program.
    pub version: Label,
    /// Digest of the sources of the program, which change more often than its version.
    pub sources: u32,
    /// What the disc gives to a battle, which is the same in every edition of the game.
    pub disc: Label,
    /// Digest of the content that everybody plays with.
    pub content: u32,
}

impl Fingerprint {
    /// What prevents a computer with another game from playing with this one, the most important thing first.
    #[must_use]
    pub fn difference(&self, theirs: &Self) -> Option<Difference> {
        if self.version != theirs.version || self.sources != theirs.sources {
            return Some(Difference::Version);
        }
        if self.content != theirs.content {
            return Some(Difference::Content);
        }
        // The content changes what the disc gives.
        (self.disc != theirs.disc).then(|| Difference::Disc {
            theirs: theirs.disc.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(text: &str) -> Label {
        text.parse().expect("a label")
    }

    #[test]
    fn a_computer_is_told_what_differs() {
        let ours = Fingerprint {
            version: label("0.1.0"),
            sources: 7,
            disc: label("1a2b3c4d"),
            content: 1,
        };
        assert_eq!(ours.difference(&ours.clone()), None);
        let other = Fingerprint {
            disc: label("2b3c4d5e"),
            ..ours.clone()
        };
        assert_eq!(
            ours.difference(&other),
            Some(Difference::Disc {
                theirs: label("2b3c4d5e")
            })
        );
        let other = Fingerprint { content: 2, ..other };
        assert_eq!(ours.difference(&other), Some(Difference::Content));
        let other = Fingerprint { sources: 8, ..other };
        assert_eq!(ours.difference(&other), Some(Difference::Version));
    }
}
