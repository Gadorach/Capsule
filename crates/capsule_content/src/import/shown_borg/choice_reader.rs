use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable};

use super::choice_step::ChoiceStep;
use crate::import::condition::Comparison;
use crate::import::{BorgKind, ImportError};

/// Most instructions followed for a borg.
const LONGEST_CHOICE: usize = 400;
const INSTRUCTION_SIZE: u32 = 4;

/// Reads the numbers a function gives some borgs, by following it for each of them.
///
/// Such a function only compares the number of the borg, then writes constants in the unit.
pub(super) struct ChoiceReader<'a> {
    pub(super) executable: &'a DolExecutable,
    /// The first instruction that is followed.
    pub(super) function: Address,
    /// Middle of the small constants of the game.
    pub(super) constants: Address,
}

impl ChoiceReader<'_> {
    /// The number the function writes in a field, or nothing when it leaves the field as it is.
    pub(super) fn choose(&self, borg: BorgKind, field: i32) -> Result<Option<f32>, ImportError> {
        let borg = borg.number().cast_signed();
        let mut numbers = BTreeMap::new();
        let mut result = None;
        let mut chosen = None;
        let mut place = self.function;
        for _ in 0..LONGEST_CHOICE {
            let code = self.executable.u32(place)?;
            let unknown = || ImportError::UnknownInstruction { address: place, code };
            let mut distance = INSTRUCTION_SIZE.cast_signed();
            match ChoiceStep::read(code).ok_or_else(unknown)? {
                ChoiceStep::ReadBorg => {}
                ChoiceStep::Compare(other) => {
                    result = Some(Comparison::from(borg.cmp(&other)));
                }
                ChoiceStep::Jump { when, distance: jump } => {
                    if when.holds(result) {
                        distance = jump;
                    }
                }
                ChoiceStep::Return(when) => {
                    if when.holds(result) {
                        return Ok(chosen);
                    }
                }
                ChoiceStep::Load { register, distance } => {
                    let constant = Address(self.constants.0.wrapping_add_signed(distance));
                    numbers.insert(register, self.executable.f32(constant)?);
                }
                ChoiceStep::Store {
                    register,
                    field: written,
                } => {
                    if written == field {
                        chosen = Some(*numbers.get(&register).ok_or_else(unknown)?);
                    }
                }
            }
            place = Address(place.0.wrapping_add_signed(distance));
        }
        Err(ImportError::EndlessChoice {
            function: self.function,
        })
    }
}
