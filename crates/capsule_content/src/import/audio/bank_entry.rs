use capsule_disc::bytes::{ByteView, OutOfBounds};

const KIND: usize = 0;
const PROGRAM: usize = 2;
const NOTE: usize = 3;
const CHANNEL: usize = 6;
const PRIORITY: usize = 7;
const VOLUME: usize = 8;
const LINK: usize = 15;

const START: i8 = 0;
const END: i8 = 1;

/// Bit of the channel of the sounds that end the others on it.
const EXCLUSIVE: u8 = 0x80;
/// Stands for a value that is not given.
const NONE: u8 = 0xff;
/// The highest volume.
const FULL_VOLUME: u8 = 127;

/// What an entry of the list of sounds does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BankOrder {
    /// Starts a sound.
    Start,
    /// Ends the sound with the same key.
    End,
    /// Nothing.
    Unused,
}

/// Which sound of a bank an entry is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BankKey {
    /// The program.
    pub(super) program: u8,
    /// The note of the program.
    pub(super) note: u8,
    /// The channel it is played on.
    pub(super) channel: u8,
}

/// An entry of the list of sounds of a bank.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct BankEntry {
    pub(super) order: BankOrder,
    pub(super) key: BankKey,
    /// Whether it ends the other sounds of its channel.
    pub(super) is_exclusive: bool,
    /// Rank among the sounds of its channel.
    pub(super) priority: u8,
    /// How loud it is, from 0 to 1.
    pub(super) volume: f32,
    /// Position of the entry that goes with it.
    pub(super) link: Option<usize>,
}

impl BankEntry {
    /// Number of bytes of an entry.
    pub(super) const SIZE: usize = 0x10;

    /// Reads the entry at the start of `record`.
    pub(super) fn read(record: ByteView) -> Result<Self, OutOfBounds> {
        let given = |value: u8| (value != NONE).then_some(value);
        let channel = record.u8(CHANNEL)?;
        let volume = given(record.u8(VOLUME)?).unwrap_or(FULL_VOLUME);
        Ok(Self {
            order: match record.i8(KIND)? {
                START => BankOrder::Start,
                END => BankOrder::End,
                _ => BankOrder::Unused,
            },
            key: BankKey {
                program: record.u8(PROGRAM)?,
                note: record.u8(NOTE)?,
                channel: channel & !EXCLUSIVE,
            },
            is_exclusive: channel & EXCLUSIVE != 0,
            priority: record.u8(PRIORITY)?,
            volume: f32::from(volume) / f32::from(FULL_VOLUME),
            link: given(record.u8(LINK)?).map(usize::from),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_starts_a_sound_or_ends_one() {
        let mut record = [0; BankEntry::SIZE];
        record[PROGRAM] = 1;
        record[NOTE] = 60;
        record[CHANNEL] = EXCLUSIVE | 3;
        record[VOLUME] = NONE;
        record[LINK] = NONE;
        let entry = BankEntry::read(ByteView::new(&record)).expect("the record is complete");
        let key = BankKey {
            program: 1,
            note: 60,
            channel: 3,
        };
        assert_eq!(
            (entry.order, entry.key, entry.is_exclusive),
            (BankOrder::Start, key, true)
        );
        assert_eq!((entry.volume, entry.link), (1.0, None));
        record[KIND] = 1;
        record[LINK] = 7;
        let entry = BankEntry::read(ByteView::new(&record)).expect("the record is complete");
        assert_eq!(
            (entry.order, entry.key, entry.link),
            (BankOrder::End, key, Some(7))
        );
    }
}
