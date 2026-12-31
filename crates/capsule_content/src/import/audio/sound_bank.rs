use capsule_disc::bytes::{ByteView, OutOfBounds};

use super::bank_entry::{BankEntry, BankKey, BankOrder};
use super::bank_programs::{BankPiece, BankPrograms};

/// Position of the number of entries in the list of sounds.
const COUNT: usize = 0x0c;
/// Position of the first entry in the list of sounds.
const ENTRIES: usize = 0x10;

/// Position of the offset of the programs in the description.
const PROGRAMS: usize = 0x14;
/// Position of the offset of the samples in the description.
const SAMPLES: usize = 0x18;

/// The short sounds of a file of the disc.
#[derive(Debug)]
pub(super) struct SoundBank {
    entries: Vec<(BankEntry, Vec<BankPiece>)>,
}

impl SoundBank {
    /// Reads the list of the sounds, which orders what the description of the recordings holds.
    pub(super) fn read(list: ByteView, description: ByteView) -> Result<Self, OutOfBounds> {
        let programs = BankPrograms {
            programs: description.tail(description.size(PROGRAMS)?)?,
            samples: description.tail(description.size(SAMPLES)?)?,
        };
        let count = list.u32_little_endian(COUNT)? as usize;
        let entries = (0..count).map(|index| {
            let entry = BankEntry::read(list.tail(ENTRIES + index * BankEntry::SIZE)?)?;
            let pieces = programs.pieces(entry.key.program, entry.key.note)?;
            Ok((entry, pieces))
        });
        Ok(Self {
            entries: entries.collect::<Result<_, _>>()?,
        })
    }

    /// Number of sounds, some of which are empty.
    pub(super) const fn len(&self) -> usize {
        self.entries.len()
    }

    /// What a sound plays: the entries that go together, each with its volume and its pieces.
    pub(super) fn layers(&self, sound: usize) -> Vec<(BankEntry, &[BankPiece])> {
        let mut layers = Vec::new();
        let mut volume = 1.0;
        let mut next = Some(sound);
        while let Some((entry, pieces)) = next.and_then(|index| self.entries.get(index)) {
            if entry.order != BankOrder::Start || layers.len() == self.entries.len() {
                break;
            }
            volume *= entry.volume;
            layers.push((BankEntry { volume, ..*entry }, pieces.as_slice()));
            next = entry.link;
        }
        layers
    }

    /// The key of the sound that another one ends.
    pub(super) fn ended(&self, sound: usize) -> Option<BankKey> {
        let (entry, _) = self.entries.get(sound)?;
        (entry.order == BankOrder::End).then_some(entry.key)
    }
}
