use serde::Deserialize;

use super::LayoutField;

/// A table of the disc that describes something of some projectiles, or of some parts of the borgs.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutTable {
    /// Name of the table in the profile of the disc, or nothing for the one the borg names.
    #[serde(default)]
    pub table: Option<String>,
    /// Bytes of a record.
    pub size: u32,
    /// What decides the record that is read.
    #[serde(default)]
    pub index: RecordIndex,
    /// What the records are made of.
    pub fields: Vec<LayoutField>,
}

/// What decides the record that is read in a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordIndex {
    /// The number of the shot.
    #[default]
    Record,
    /// The place the shot leaves from.
    Place,
    /// The position of the borg in its family.
    Variant,
}
