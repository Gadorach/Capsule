use serde::Deserialize;

/// Bytes of the numbers of a record before its tracks, when nothing else is between them.
const SHORT_HEAD: u32 = 0x04;
/// The same with a place between them.
const LONG_HEAD: u32 = 0x10;
/// Bytes of the address of a track.
const TRACK: u32 = 0x04;
/// Bytes of a record that tells how its piece lies on a unit.
const PLACED_SIZE: u32 = 0x24;

/// Where the numbers of a piece of an effect are in its record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordForm {
    /// The number of the piece in two bytes, then its length and its two tracks.
    #[default]
    Plain,
    /// The number of the piece in one byte, with marks after it.
    Marked,
    /// The number of the piece in one byte, after a mark that tells whether its colours are those of its team.
    Coloured,
    /// The number of the piece in one byte, and how it lies on a unit between it and its tracks.
    Placed,
    /// The numbers of the pieces of both sides in one byte each, and where they are between them and their tracks.
    Sided,
    /// The number of a single piece in one byte, and the list of the ways its size can change.
    Varied,
    /// The numbers of several pieces in one byte each, that share their length and the way their size changes.
    Several,
}

impl RecordForm {
    /// Bytes from a record to the next one.
    pub(super) const fn size(self) -> u32 {
        match self {
            Self::Plain | Self::Marked | Self::Coloured => SHORT_HEAD + TRACK * 2,
            Self::Placed => PLACED_SIZE,
            Self::Sided | Self::Varied => LONG_HEAD + TRACK * 2,
            Self::Several => SHORT_HEAD + TRACK,
        }
    }

    /// Place of the tracks in a record.
    pub(super) const fn tracks(self) -> u32 {
        match self {
            Self::Plain | Self::Marked | Self::Coloured | Self::Several => SHORT_HEAD,
            Self::Placed | Self::Sided | Self::Varied => LONG_HEAD,
        }
    }

    /// Whether every piece comes from the same record.
    pub(super) const fn is_shared(self) -> bool {
        matches!(self, Self::Varied | Self::Several)
    }
}
