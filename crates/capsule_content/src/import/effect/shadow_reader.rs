use capsule_disc::executable::{Address, DolExecutable};

use crate::definition::shadow::BorgShadow;
use crate::import::{BorgKind, ImportError};

const WORD_SIZE: u32 = 4;
const RECORD_SIZE: u32 = 0x0c;
const JOINT: u32 = 0x00;
const KIND: u32 = 0x02;
const SIZE: u32 = 0x04;
/// Place of the number of the outline in a record, whose upper half is empty.
const OUTLINE: u32 = 0x0a;
/// List of the borgs that have no shadow.
const NO_LIST: i8 = -1;

/// Reads the shadows of the borgs.
pub(in crate::import) struct ShadowReader<'a> {
    pub(in crate::import) executable: &'a DolExecutable,
    /// The lists of shadows.
    pub(in crate::import) lists: Address,
    /// The list of each borg, by family.
    pub(in crate::import) borgs: Address,
    /// Names of the shapes, by kind, then by outline.
    pub(in crate::import) shapes: &'a [Vec<String>],
}

impl ShadowReader<'_> {
    /// The shadows of a borg.
    pub(in crate::import) fn read(&self, borg: BorgKind) -> Result<Vec<BorgShadow>, ImportError> {
        let executable = self.executable;
        let mut shadows = Vec::new();
        let Some(family) = executable.table_pointer(self.borgs, borg.family)? else {
            return Ok(shadows);
        };
        let list = executable.i8(family.offset(borg.variant))?;
        if list == NO_LIST {
            return Ok(shadows);
        }
        let list = self.lists.offset(u32::from(list.unsigned_abs()) * WORD_SIZE);
        let Some(mut record) = executable.pointer(list)? else {
            return Ok(shadows);
        };
        // A joint below zero ends the list.
        while let Ok(joint) = usize::try_from(executable.i16(record.offset(JOINT))?) {
            let kind = executable.u16(record.offset(KIND))?;
            let outline = executable.u16(record.offset(OUTLINE))?;
            let shapes = self.shapes.get(usize::from(kind));
            let shape = shapes.and_then(|shapes| shapes.get(usize::from(outline)));
            shadows.push(BorgShadow {
                joint,
                shape: shape
                    .cloned()
                    .ok_or(ImportError::UnknownShadow { kind, outline })?,
                size: executable.f32(record.offset(SIZE))?,
            });
            record = record.offset(RECORD_SIZE);
        }
        Ok(shadows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTS: Address = Address(0x8000_4000);

    /// One list of two shadows, then what the borgs of the first family have.
    fn executable() -> DolExecutable {
        let place = |word: u32| LISTS.offset(word * WORD_SIZE).0;
        let words = [
            place(1),
            16 << 16,
            1.0_f32.to_bits(),
            0,
            1,
            2.0_f32.to_bits(),
            1,
            0xffff_0000,
            place(9),
            0x00ff_0000,
        ];
        let bytes = words.into_iter().flat_map(u32::to_be_bytes).collect();
        DolExecutable::new([(LISTS, bytes)])
    }

    fn read(variant: u32, shapes: &[Vec<String>]) -> Result<Vec<BorgShadow>, ImportError> {
        ShadowReader {
            executable: &executable(),
            lists: LISTS,
            borgs: LISTS.offset(8 * WORD_SIZE),
            shapes,
        }
        .read(BorgKind { family: 0, variant })
    }

    #[test]
    fn each_borg_has_the_shadows_of_its_list() {
        let shapes = [
            vec!["foot".to_owned()],
            vec!["body".to_owned(), "long_body".to_owned()],
        ];
        let shadows = read(0, &shapes).unwrap();
        let shadow = |joint, shape: &str, size| BorgShadow {
            joint,
            shape: shape.to_owned(),
            size,
        };
        assert_eq!(shadows, [shadow(16, "foot", 1.0), shadow(0, "long_body", 2.0)]);
        assert!(read(1, &shapes).unwrap().is_empty());
    }

    #[test]
    fn a_shape_without_a_name_is_refused() {
        let shadows = read(0, &[vec!["foot".to_owned()]]);
        assert!(matches!(
            shadows,
            Err(ImportError::UnknownShadow { kind: 1, outline: 1 })
        ));
    }
}
