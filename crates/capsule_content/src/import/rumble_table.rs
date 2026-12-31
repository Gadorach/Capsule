use capsule_disc::executable::{Address, DolExecutable};

use super::{ImportError, RumbleBindings};
use crate::definition::rumble::{RumblePattern, RumbleStep};
use crate::definition::{DefinitionKind, TableDefinition};
use crate::layer::DefinitionKey;

const POINTER_SIZE: u32 = 4;
const STEP_SIZE: u32 = 2;
/// Step that ends a pattern.
const END: u16 = 0xffff;
const SHAKES: u16 = 0x8000;
const LENGTH: u16 = 0x1fff;

/// Reads how the controllers vibrate, from the list of the patterns.
pub(super) fn read_rumble(
    executable: &DolExecutable,
    list: Address,
    bindings: &RumbleBindings,
) -> Result<TableDefinition, ImportError> {
    let rows = (0..bindings.pattern_count).map(|number| {
        let start = Address(executable.u32(list.offset(number * POINTER_SIZE))?);
        let pattern = RumblePattern {
            steps: read_steps(|position| Ok(executable.u16(start.offset(position * STEP_SIZE))?))?,
        };
        toml::Table::try_from(pattern).map_err(|source| ImportError::Unwritable {
            key: DefinitionKey {
                kind: DefinitionKind::Table,
                id: bindings.id.clone(),
            },
            source,
        })
    });
    Ok(TableDefinition {
        rows: rows.collect::<Result<_, _>>()?,
        values: toml::Table::new(),
    })
}

fn read_steps(read: impl Fn(u32) -> Result<u16, ImportError>) -> Result<Vec<RumbleStep>, ImportError> {
    let mut steps = Vec::new();
    for position in 0.. {
        let step = read(position)?;
        if step == END {
            break;
        }
        let ticks = (step & LENGTH).into();
        // Some patterns end with a rest that does not last.
        if ticks > 0 {
            steps.push(RumbleStep {
                shakes: step & SHAKES != 0,
                ticks,
            });
        }
    }
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_goes_on_until_its_end() {
        let words = [0x801e, 0x4003, 0x8014, 0x4000, END, 0x8001];
        let steps = read_steps(|position| Ok(words[position as usize])).expect("a pattern");
        let expected = [(true, 30), (false, 3), (true, 20)];
        let expected = expected.map(|(shakes, ticks)| RumbleStep { shakes, ticks });
        assert_eq!(steps, expected);
    }
}
