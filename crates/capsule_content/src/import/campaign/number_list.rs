use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use crate::definition::common::DefinitionId;
use crate::import::ImportError;
use crate::import::borg_names::BorgNames;

const NUMBER_SIZE: u32 = 2;

/// Reads the borgs of a list, that a negative number ends.
pub(super) fn read_borgs(
    executable: &DolExecutable,
    names: &BorgNames,
    list: Address,
) -> Result<Vec<DefinitionId>, ImportError> {
    numbers(executable, list)
        .map(|number| names.of(number?))
        .collect()
}

fn numbers(
    executable: &DolExecutable,
    list: Address,
) -> impl Iterator<Item = Result<u16, DolExecutableError>> {
    let mut next = list;
    std::iter::from_fn(move || {
        let number = executable.i16(next).map(|number| u16::try_from(number).ok());
        next = next.offset(NUMBER_SIZE);
        number.transpose()
    })
}
