use rhai::Dynamic;

use super::field_writer::FieldWriter;

/// Changes a field, or gives back the type that was expected.
pub(crate) type WriteField<T> = fn(&mut T, Dynamic) -> Result<(), &'static str>;

/// Something the scripts can read in a value, and maybe change.
pub(crate) struct ScriptField<T: 'static> {
    /// Name in the scripts.
    pub(crate) name: &'static str,
    /// Reads it.
    pub(crate) read: fn(&T) -> Dynamic,
    /// Changes it, unless the scripts cannot.
    pub(crate) write: Option<WriteField<T>>,
}

impl<T> ScriptField<T> {
    /// The field with a name.
    pub(crate) fn find(fields: impl IntoIterator<Item = &'static Self>, name: &str) -> Option<&'static Self> {
        fields.into_iter().find(|field| field.name == name)
    }

    /// What changes the field, unless the scripts cannot.
    pub(super) fn writer(&self) -> Option<FieldWriter<T>> {
        self.write.map(|write| FieldWriter {
            name: self.name,
            write,
        })
    }
}
