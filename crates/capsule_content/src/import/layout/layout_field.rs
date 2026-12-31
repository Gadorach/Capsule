use serde::Deserialize;

use super::FieldMeaning;
use crate::import::record::FieldKind;

/// A field of a record that describes a projectile, or a part of a borg.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutField {
    /// Path of the field in the definition, such as `homing.turn`.
    pub name: String,
    /// Position of its first byte in the record.
    pub at: u32,
    /// What it is made of.
    pub kind: FieldKind,
    /// Number of values, which become a list, or nothing for a value alone.
    #[serde(default)]
    pub count: Option<u32>,
    /// Number that stands for nothing at all, if there is one.
    #[serde(default)]
    pub none: Option<i64>,
    /// What the numbers are multiplied by, if anything.
    #[serde(default)]
    pub scale: Option<f64>,
    /// What the number stands for.
    #[serde(default)]
    pub means: FieldMeaning,
}
