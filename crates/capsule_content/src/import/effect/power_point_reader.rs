use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::FamilyLists;
use crate::definition::borg::BodyPoint;
use crate::import::BorgKind;

const WORD_SIZE: u32 = 4;
/// A list is the number of its points, then their place.
const LIST_SIZE: u32 = 2 * WORD_SIZE;
const POINT_SIZE: u32 = 0x14;
const SIZE: u32 = 0x04;
const OFFSET: u32 = 0x08;

/// Reads the points of the bodies where a power shows.
pub(in crate::import) struct PowerPointReader<'a> {
    pub(in crate::import) executable: &'a DolExecutable,
    /// The lists of points.
    pub(in crate::import) lists: Address,
    /// The families that have a list for each borg, the others sharing the first one.
    pub(in crate::import) families: &'a [FamilyLists],
}

impl PowerPointReader<'_> {
    /// The points of a borg.
    pub(in crate::import) fn read(&self, borg: BorgKind) -> Result<Vec<BodyPoint>, DolExecutableError> {
        let executable = self.executable;
        let mut families = self.families.iter();
        let lists = families.find(|lists| lists.family == borg.family);
        let list = lists.map_or(0, |lists| lists.first + borg.variant);
        let list = self.lists.offset(list * LIST_SIZE);
        let count = executable.u32(list)?;
        let Some(points) = executable.pointer(list.offset(WORD_SIZE))? else {
            return Ok(Vec::new());
        };
        let points = (0..count).map(|position| {
            let point = points.offset(position * POINT_SIZE);
            let number = |place: u32| executable.f32(point.offset(place));
            let offset = |axis: u32| number(OFFSET + axis * WORD_SIZE);
            Ok(BodyPoint {
                joint: executable.u32(point)? as usize,
                offset: [offset(0)?, offset(1)?, offset(2)?],
                size: number(SIZE)?,
            })
        });
        points.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTS: Address = Address(0x8000_4000);

    #[test]
    fn a_family_can_have_a_list_for_each_borg() {
        let points = LISTS.offset(3 * LIST_SIZE);
        let words = [
            1,
            points.0,
            0,
            0,
            1,
            points.offset(POINT_SIZE).0,
            3,
            1.0_f32.to_bits(),
            0,
            0,
            0,
            2,
            1.5_f32.to_bits(),
            0,
            37.0_f32.to_bits(),
            0,
        ];
        let bytes = words.into_iter().flat_map(u32::to_be_bytes).collect();
        let executable = DolExecutable::new([(LISTS, bytes)]);
        let reader = PowerPointReader {
            executable: &executable,
            lists: LISTS,
            families: &[FamilyLists { family: 5, first: 1 }],
        };
        let read = |family, variant| reader.read(BorgKind { family, variant }).unwrap();
        assert_eq!((read(0, 7)[0].joint, read(0, 7)[0].size), (3, 1.0));
        assert_eq!((read(5, 1)[0].joint, read(5, 1)[0].offset), (2, [0.0, 37.0, 0.0]));
    }
}
