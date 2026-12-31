use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable};
use toml::{Table, Value};

use super::identifiers::operand_id;
use super::{CodeBinding, OperandKind};
use crate::definition::campaign::{Condition, StoryStep};
use crate::import::ImportError;

const WORD_SIZE: u32 = 2;
/// Ends a list of codes.
const END: u8 = 0x2e;
/// Separates lists of conditions one of which is enough.
const OR: u8 = 0x13;

/// Reads the lists of codes of the campaign.
pub(super) struct CodeReader<'a> {
    pub(super) executable: &'a DolExecutable,
    pub(super) operand_kinds: &'a BTreeMap<String, OperandKind>,
}

/// A code with its operands.
struct Code {
    code: u8,
    operands: Vec<u16>,
}

impl CodeReader<'_> {
    /// The steps of a scene.
    pub(super) fn steps(
        &self,
        list: Option<Address>,
        bindings: &[CodeBinding],
    ) -> Result<Vec<StoryStep>, ImportError> {
        self.codes(list)?
            .iter()
            .map(|code| {
                let (act, values) = self.named(code, bindings)?;
                Ok(StoryStep { act, values })
            })
            .collect()
    }

    /// Lists of conditions, one of which is enough.
    pub(super) fn conditions(
        &self,
        list: Option<Address>,
        bindings: &[CodeBinding],
    ) -> Result<Vec<Vec<Condition>>, ImportError> {
        let codes = self.codes(list)?;
        codes
            .split(|code| code.code == OR)
            .filter(|codes| !codes.is_empty())
            .map(|codes| {
                let conditions = codes.iter().map(|code| {
                    let (test, values) = self.named(code, bindings)?;
                    Ok(Condition { test, values })
                });
                conditions.collect()
            })
            .collect()
    }

    fn codes(&self, list: Option<Address>) -> Result<Vec<Code>, ImportError> {
        let mut codes = Vec::new();
        let Some(mut next) = list else {
            return Ok(codes);
        };
        let mut read = || {
            let word = self.executable.u16(next);
            next = next.offset(WORD_SIZE);
            word
        };
        loop {
            let [count, code] = read()?.to_be_bytes();
            if code == END {
                return Ok(codes);
            }
            let operands = (0..count).map(|_| read()).collect::<Result<_, _>>()?;
            codes.push(Code { code, operands });
        }
    }

    /// The name of a code, and its operands by name.
    fn named(&self, code: &Code, bindings: &[CodeBinding]) -> Result<(String, Table), ImportError> {
        let binding = bindings
            .iter()
            .find(|binding| binding.code == code.code && binding.operands.len() == code.operands.len());
        let binding = binding.ok_or(ImportError::UnknownCode {
            code: code.code,
            operands: code.operands.len(),
        })?;
        let mut marks = Table::new();
        let mut operands = code.operands.clone();
        if let Some(mark) = &binding.mark {
            for (_, operand) in binding
                .operands
                .iter()
                .zip(&mut operands)
                .filter(|(name, _)| **name == mark.operand)
            {
                if *operand & mark.bit != 0 {
                    *operand &= !mark.bit;
                    marks.insert(mark.name.clone(), Value::Boolean(true));
                }
            }
        }
        let values = binding.operands.iter().zip(&operands).map(|(name, &operand)| {
            let value = match self.operand_kinds.get(name) {
                Some(&kind) => Value::String(operand_id(kind, operand)?.to_string()),
                None => Value::Integer(operand.cast_signed().into()),
            };
            Ok((name.clone(), value))
        });
        let mut values = values.collect::<Result<Table, ImportError>>()?;
        values.extend(marks);
        Ok((binding.name.clone(), values))
    }
}
