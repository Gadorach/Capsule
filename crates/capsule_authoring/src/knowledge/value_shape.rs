use toml::Value;

/// What sort of thing a value is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValueShape {
    /// Yes or no.
    Truth,
    /// A number without anything after the point.
    Whole,
    /// Any number.
    Decimal,
    /// Some text.
    Text,
    /// Several values, in order.
    List,
    /// Several values, by name.
    Table,
}

impl ValueShape {
    /// The shape of a value.
    #[must_use]
    pub const fn of(value: &Value) -> Self {
        match value {
            Value::Boolean(_) => Self::Truth,
            Value::Integer(_) => Self::Whole,
            Value::Float(_) => Self::Decimal,
            Value::String(_) | Value::Datetime(_) => Self::Text,
            Value::Array(_) => Self::List,
            Value::Table(_) => Self::Table,
        }
    }
}
