/// A step on the way to a value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FieldStep {
    /// Into the field of a table.
    Field(String),
    /// Into an item of a list, from 0.
    Item(usize),
}
