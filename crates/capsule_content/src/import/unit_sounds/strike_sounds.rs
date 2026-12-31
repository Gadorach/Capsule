use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use crate::definition::audio::SoundName;

/// Number of kinds of hits, apart from the bits that change them.
const KIND_COUNT: u32 = 13;
const SOUND_SIZE: u32 = 2;
/// Kind of a hit that makes no sound.
const SILENT: u8 = 0xff;
/// Bit of a kind that depends on the size of the victim.
const BY_SIZE: u8 = 0x80;
/// Bits of the kind for the smallest victims, the next ones being those of the larger ones.
const SMALLEST: u8 = 0x7c;
/// Number of sizes.
const SIZE_COUNT: u8 = 4;
/// Bit of a kind whose sounds are the ones of the second list.
const IN_SECOND_LIST: u8 = 0x40;
/// Distance from the sounds of a list to those of the next one.
const LIST_DISTANCE: i64 = 24;
/// Sounds that a hit makes in turn.
const TURN_COUNT: i64 = 2;

/// The sounds of the hits.
#[derive(Debug, Clone)]
pub(in crate::import) struct StrikeSounds {
    /// First sound of each kind of hit.
    firsts: Vec<i16>,
}

impl StrikeSounds {
    /// Reads the table of the first sounds.
    pub(in crate::import) fn read(
        executable: &DolExecutable,
        table: Address,
    ) -> Result<Self, DolExecutableError> {
        let firsts = (0..KIND_COUNT).map(|kind| executable.i16(table.offset(kind * SOUND_SIZE)));
        Ok(Self {
            firsts: firsts.collect::<Result<_, _>>()?,
        })
    }

    /// The sounds a kind of hit makes in turn, for each size of the victim.
    pub(in crate::import) fn of_kind(&self, kind: u8) -> Vec<Vec<SoundName>> {
        sized_kinds(kind)
            .into_iter()
            .filter_map(|kind| {
                let first = self.firsts.get(usize::from(kind & !IN_SECOND_LIST))?;
                let list = if kind & IN_SECOND_LIST == 0 {
                    0
                } else {
                    LIST_DISTANCE
                };
                let first = i64::from(*first) + list;
                Some((first..first + TURN_COUNT).map(SoundName::Number).collect())
            })
            .collect()
    }
}

/// The kind of a hit for each size of the victim.
fn sized_kinds(kind: u8) -> Vec<u8> {
    if kind == SILENT {
        Vec::new()
    } else if kind & BY_SIZE == 0 {
        vec![kind]
    } else {
        (0..SIZE_COUNT).map(|size| (kind & SMALLEST) + size).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sounds() -> StrikeSounds {
        StrikeSounds {
            firsts: (0..13).map(|kind| 48 + kind * 2).collect(),
        }
    }

    #[test]
    fn a_hit_has_two_sounds_in_turn() {
        let numbers = |kind| {
            let sounds = sounds().of_kind(kind);
            assert_eq!(sounds.len(), 1);
            sounds[0].clone()
        };
        assert_eq!(numbers(5), [SoundName::Number(58), SoundName::Number(59)]);
        assert_eq!(numbers(0x45), [SoundName::Number(82), SoundName::Number(83)]);
    }

    #[test]
    fn a_hit_can_be_silent_or_follow_the_size_of_the_victim() {
        assert!(sounds().of_kind(0xff).is_empty());
        assert_eq!(sized_kinds(0x86), [4, 5, 6, 7]);
        assert_eq!(sized_kinds(0xc8), [0x48, 0x49, 0x4a, 0x4b]);
        assert_eq!(sounds().of_kind(0x84).len(), 4);
    }
}
