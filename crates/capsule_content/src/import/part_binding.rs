use serde::Deserialize;
use toml::Table;

use super::layout::ShotRecord;

/// A part of the body of a borg, in the tables of the disc.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartBinding {
    /// Its layout.
    pub layout: String,
    /// The table of its layout that has no name, if there is one.
    #[serde(default)]
    pub table: Option<String>,
    /// Its record, which a layout without tables does not need.
    #[serde(default)]
    pub record: ShotRecord,
    /// What the borg changes in the definition its layout gives.
    #[serde(default)]
    pub changes: Table,
}
