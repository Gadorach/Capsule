use serde::Deserialize;

use super::RecordBinding;

/// A table only the scripts understand.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableBinding {
    /// Number of records.
    pub count: u32,
    /// Bytes of a record.
    pub size: u32,
    /// Fields of a record.
    pub fields: RecordBinding,
}
