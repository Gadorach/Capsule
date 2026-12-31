use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};
use serde::Deserialize;
use toml::{Table, Value};

use super::FieldKind;

/// How a record of the disc becomes a table.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(transparent)]
pub struct RecordBinding(pub Vec<FieldBinding>);

/// A field of a record.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldBinding {
    /// Name of the field.
    pub name: String,
    /// Position of its first byte in the record.
    pub at: u32,
    /// What it is made of.
    pub kind: FieldKind,
    /// Number of values, which become a list, or nothing for a value alone.
    #[serde(default)]
    pub count: Option<u32>,
    /// Whether the record has the address of the values instead of the values.
    #[serde(default)]
    pub is_elsewhere: bool,
}

impl FieldBinding {
    /// Reads the field of the record at an address, which is an empty list when its values are nowhere.
    fn read(&self, executable: &DolExecutable, record: Address) -> Result<Value, DolExecutableError> {
        let place = record.offset(self.at);
        let values = if self.is_elsewhere {
            executable.pointer(place)?
        } else {
            Some(place)
        };
        match values {
            Some(values) => self.kind.read_all(executable, values, self.count),
            None => Ok(Value::Array(Vec::new())),
        }
    }
}

impl RecordBinding {
    /// Reads the record at an address.
    pub(in crate::import) fn read(
        &self,
        executable: &DolExecutable,
        record: Address,
    ) -> Result<Table, DolExecutableError> {
        self.0
            .iter()
            .map(|field| Ok((field.name.clone(), field.read(executable, record)?)))
            .collect()
    }
}

/// The part of a value made of some bits.
pub(in crate::import) const fn bits(value: u8, mask: u8) -> u32 {
    ((value & mask) >> mask.trailing_zeros()) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_in_the_record_or_where_it_tells() {
        const RECORD: Address = Address(0x8000_1000);
        let words = [0x8000_100c_u32, 0, 7, 0x0102_0304];
        let data = words.iter().flat_map(|word| word.to_be_bytes()).collect();
        let executable = DolExecutable::new([(RECORD, data)]);
        let binding: RecordBinding = toml::from_str::<Table>(
            r#"
            fields = [
                { name = "far", at = 0, kind = "i8", count = 3, is_elsewhere = true },
                { name = "nowhere", at = 4, kind = "i8", count = 3, is_elsewhere = true },
                { name = "near", at = 8, kind = "i32" },
            ]
            "#,
        )
        .expect("valid table")["fields"]
            .clone()
            .try_into()
            .expect("valid binding");
        let read = binding.read(&executable, RECORD).expect("mapped");
        assert_eq!(read["far"], Value::Array([1, 2, 3].map(Value::Integer).to_vec()));
        assert_eq!(read["nowhere"], Value::Array(Vec::new()));
        assert_eq!(read["near"], Value::Integer(7));
    }
}
