use capsule_disc::executable::{Address, DolExecutable};
use toml::Value;

use super::CodeBinding;
use crate::definition::campaign::StoryStep;
use crate::import::ImportError;

/// Number of the missions where nobody speaks before the battle.
const SILENCE: u32 = 0;
/// Ends a dialogue.
const END: u8 = 2;

/// Reads what is said before the battles.
pub(super) struct DialogueReader<'a> {
    pub(super) executable: &'a DolExecutable,
    /// The dialogues, by number.
    pub(super) dialogues: Address,
    pub(super) bindings: &'a [CodeBinding],
}

impl DialogueReader<'_> {
    /// The steps of a dialogue.
    ///
    /// Unlike in the other lists of codes, everything is a byte, and nothing tells how many operands follow.
    pub(super) fn read(&self, number: u32) -> Result<Vec<StoryStep>, ImportError> {
        let mut steps = Vec::new();
        if number == SILENCE {
            return Ok(steps);
        }
        let Some(mut next) = self.executable.table_pointer(self.dialogues, number)? else {
            return Ok(steps);
        };
        let mut read = || {
            let byte = self.executable.u8(next);
            next = next.offset(1);
            byte
        };
        loop {
            let code = read()?;
            let binding = self.bindings.iter().find(|binding| binding.code == code);
            let binding = binding.ok_or(ImportError::UnknownCode { code, operands: 0 })?;
            let mut values = toml::Table::new();
            for name in &binding.operands {
                values.insert(name.clone(), Value::Integer(read()?.into()));
            }
            steps.push(StoryStep {
                act: binding.name.clone(),
                values,
            });
            if code == END {
                return Ok(steps);
            }
        }
    }
}
