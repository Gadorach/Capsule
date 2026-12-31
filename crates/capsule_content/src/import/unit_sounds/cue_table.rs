use capsule_disc::bytes::{ByteView, OutOfBounds};
use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use crate::definition::audio::SoundName;
use crate::definition::borg::sounds::SoundCue;

const CUE_SIZE: usize = 8;
const CUE_MOMENT: usize = 0;
const CUE_REPEATS: usize = 2;
const CUE_MANNER: usize = 3;
const CUE_SOUND: usize = 4;
const CUE_NEXT: usize = 6;
/// Closes a list of cues.
const LAST_CUE: i8 = -1;

const PLAIN: u8 = 0;
/// The sound before and the one after are those of the small and of the large units.
const BY_SIZE: u8 = 1;
const NEAR: u8 = 2;
const ALSO_NEAR: u8 = 3;

/// Tracks of a body, each one with its clip.
const TRACK_COUNT: usize = 4;
/// Track of the legs.
const LEGS: usize = 1;
/// Place of the list of the first track in what describes a clip.
const FIRST_LIST: usize = 8;
const LIST_DISTANCE: usize = 8;

/// The lists of the sounds the clips of a borg make.
#[derive(Debug, Clone, Copy)]
pub(in crate::import) struct CueTable<'a> {
    data: ByteView<'a>,
    start: usize,
    /// Bits of the tracks its body has.
    tracks: u8,
}

impl<'a> CueTable<'a> {
    /// The lists at an address, for a body that has some tracks.
    pub(in crate::import) fn open(
        executable: &'a DolExecutable,
        address: Address,
        tracks: u8,
    ) -> Result<Self, DolExecutableError> {
        let (data, start) = executable.section(address)?;
        Ok(Self { data, start, tracks })
    }

    /// The sounds of the clip something describes.
    pub(in crate::import) fn cues(&self, descriptor: ByteView) -> Result<Vec<SoundCue>, OutOfBounds> {
        let mut cues = Vec::new();
        for track in (0..TRACK_COUNT).filter(|track| self.tracks & (1 << track) != 0) {
            let list = descriptor.i8(FIRST_LIST + track * LIST_DISTANCE)?;
            if let Ok(first) = usize::try_from(list) {
                self.read_list(first, track == LEGS, &mut cues)?;
            }
        }
        Ok(cues)
    }

    fn read_list(&self, first: usize, is_of_legs: bool, cues: &mut Vec<SoundCue>) -> Result<(), OutOfBounds> {
        for index in first.. {
            let place = self.start + index * CUE_SIZE;
            let number = i64::from(self.data.u16(place + CUE_SOUND)?);
            let manner = self.data.u8(place + CUE_MANNER)?;
            let of_size = |number| (manner == BY_SIZE).then_some(SoundName::Number(number));
            if matches!(manner, PLAIN | BY_SIZE | NEAR | ALSO_NEAR) {
                cues.push(SoundCue {
                    at: self.data.u16(place + CUE_MOMENT)?.into(),
                    sound: SoundName::Number(number),
                    small: of_size(number - 1),
                    large: of_size(number + 1),
                    is_near: matches!(manner, NEAR | ALSO_NEAR),
                    repeats: self.data.u8(place + CUE_REPEATS)? != 0,
                    is_of_legs,
                });
            }
            if self.data.i8(place + CUE_NEXT)? == LAST_CUE {
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTS: [u8; 24] = [
        0, 12, 1, 1, 0, 103, 0, 0, // a step that repeats
        0, 24, 1, 1, 0, 103, 0xff, 0, // the other foot
        0, 0, 0, 2, 0, 36, 0xff, 0, // heard from close by at the start
    ];

    fn table(tracks: u8) -> CueTable<'static> {
        CueTable {
            data: ByteView::new(&LISTS),
            start: 0,
            tracks,
        }
    }

    fn descriptor(lists: [u8; 2]) -> [u8; 20] {
        let mut descriptor = [0; 20];
        descriptor[FIRST_LIST] = lists[0];
        descriptor[FIRST_LIST + LIST_DISTANCE] = lists[1];
        descriptor
    }

    #[test]
    fn the_steps_belong_to_the_legs_and_follow_the_size() {
        let descriptor = descriptor([0xff, 0]);
        let cues = table(0b11)
            .cues(ByteView::new(&descriptor))
            .expect("complete lists");
        assert_eq!(cues.iter().map(|cue| cue.at).collect::<Vec<_>>(), [12.0, 24.0]);
        assert!(
            cues.iter()
                .all(|cue| cue.is_of_legs && cue.repeats && !cue.is_near)
        );
        assert_eq!(cues[0].small, Some(SoundName::Number(102)));
        assert_eq!(cues[0].large, Some(SoundName::Number(104)));
    }

    #[test]
    fn a_track_the_body_lacks_is_silent() {
        let descriptor = descriptor([2, 0]);
        let cues = table(0b01)
            .cues(ByteView::new(&descriptor))
            .expect("complete lists");
        assert_eq!(cues.len(), 1);
        assert!(cues[0].is_near && !cues[0].is_of_legs && cues[0].small.is_none());
    }
}
