use serde::{Deserialize, Serialize};

/// The side a clip is played on from its start, or the one a unit that has two fights on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipMirror {
    /// The side of the clip before it.
    #[default]
    Kept,
    /// The side it was made for.
    Plain,
    /// The other side: left and right are swapped.
    Mirrored,
    /// The side the clip before it was not on.
    Switched,
}

impl ClipMirror {
    /// Whether a clip is mirrored when the one before it was or not.
    #[must_use]
    pub const fn after(self, was_mirrored: bool) -> bool {
        match self {
            Self::Kept => was_mirrored,
            Self::Plain => false,
            Self::Mirrored => true,
            Self::Switched => !was_mirrored,
        }
    }

    /// Whether the side stays the same.
    pub(in crate::definition::borg) const fn is_kept(&self) -> bool {
        matches!(self, Self::Kept)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_some_clips_choose_their_side() {
        let sides = [
            ClipMirror::Kept,
            ClipMirror::Plain,
            ClipMirror::Mirrored,
            ClipMirror::Switched,
        ];
        assert_eq!(sides.map(|side| side.after(false)), [false, false, true, true]);
        assert_eq!(sides.map(|side| side.after(true)), [true, false, true, false]);
    }
}
