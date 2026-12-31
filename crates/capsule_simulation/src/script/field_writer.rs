use std::fmt::{self, Debug, Formatter};

use rhai::Dynamic;

use super::script_field::WriteField;

/// Changes a field of a value, by its name.
pub(crate) struct FieldWriter<T: 'static> {
    /// Name in the scripts.
    pub(super) name: &'static str,
    pub(super) write: WriteField<T>,
}

impl<T> FieldWriter<T> {
    /// Changes the field, or gives back the type that was expected.
    pub(super) fn write(&self, value: &mut T, written: Dynamic) -> Result<(), &'static str> {
        (self.write)(value, written)
    }
}

impl<T> Clone for FieldWriter<T> {
    fn clone(&self) -> Self {
        Self { ..*self }
    }
}

/// The name only, since the address of a function is not the same on two computers that compare their battles.
impl<T> Debug for FieldWriter<T> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_is_written_by_its_name() {
        let writer = FieldWriter::<f32> {
            name: "speed",
            write: |_, _| Ok(()),
        };
        assert_eq!(format!("{:?}", writer.clone()), "speed");
    }
}
