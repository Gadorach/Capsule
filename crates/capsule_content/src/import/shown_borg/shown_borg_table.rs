use capsule_disc::executable::{Address, DolExecutable};

use super::choice_reader::ChoiceReader;
use crate::import::{BorgKind, ImportError};

/// Fields of a unit that hold its height and its size.
const UNIT_HEIGHT: i32 = 0x24;
const UNIT_SIZE: i32 = 0xb4;

/// Reads how the borgs are shown when they are alone.
#[derive(Debug, Clone, Copy)]
pub(in crate::import) struct ShownBorgTable<'a> {
    pub(in crate::import) executable: &'a DolExecutable,
    /// Where the function that places and resizes the borgs starts for each family.
    pub(in crate::import) starts: Address,
    /// Middle of the small constants of the game.
    pub(in crate::import) constants: Address,
}

/// How a borg is shown when it is alone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::import) struct ShownBorg {
    /// Its size, or nothing for a borg that follows its height.
    pub(in crate::import) size: Option<f32>,
    /// How high it is.
    pub(in crate::import) rise: f32,
}

impl ShownBorgTable<'_> {
    /// How a borg is shown.
    pub(in crate::import) fn read(&self, kind: BorgKind) -> Result<ShownBorg, ImportError> {
        let start = self.executable.table_pointer(self.starts, kind.family)?;
        let Some(function) = start else {
            return Ok(ShownBorg {
                size: None,
                rise: 0.0,
            });
        };
        let choice = ChoiceReader {
            executable: self.executable,
            function,
            constants: self.constants,
        };
        Ok(ShownBorg {
            size: choice.choose(kind, UNIT_SIZE)?,
            rise: choice.choose(kind, UNIT_HEIGHT)?.unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Address = Address(0x8000_1000);
    const CONSTANTS: Address = Address(0x8000_1020);

    /// A table of a family, then a function that places it, and resizes its second borg.
    fn executable() -> DolExecutable {
        let words: [u32; 10] = [
            0x8000_1004,
            // Reads the first constant and writes it in the height.
            0xc002_0000,
            0xd003_0024,
            // Compares the number of the borg to 1, and ends for the others.
            0xa803_03e8,
            0x2c00_0001,
            0x4c82_0020,
            // Reads the second constant and writes it in the size.
            0xc002_0004,
            0xd003_00b4,
            0x4e80_0020,
            0,
        ];
        let constants = [15.0_f32.to_bits(), 0.5_f32.to_bits()];
        let data = |words: &[u32]| words.iter().flat_map(|word| word.to_be_bytes()).collect();
        DolExecutable::new([(START, data(&words)), (Address(0x8000_1028), data(&constants))])
    }

    #[test]
    fn a_borg_is_placed_with_its_family_and_can_have_a_size_of_its_own() {
        let executable = executable();
        let table = ShownBorgTable {
            executable: &executable,
            starts: START,
            constants: Address(CONSTANTS.0 + 8),
        };
        let shown = |variant| table.read(BorgKind { family: 0, variant }).expect("a borg");
        let usual = ShownBorg {
            size: None,
            rise: 15.0,
        };
        assert_eq!(shown(0), usual);
        assert_eq!(
            shown(1),
            ShownBorg {
                size: Some(0.5),
                ..usual
            }
        );
    }
}
