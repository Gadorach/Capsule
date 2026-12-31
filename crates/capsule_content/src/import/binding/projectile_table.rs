use std::fmt;

use serde::Deserialize;

/// Where a projectile is described.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum ProjectileTable {
    /// In a table the program knows.
    Format(ProjectileFormat),
    /// In the tables of a layout.
    Layout(String),
}

impl fmt::Display for ProjectileTable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Format(ProjectileFormat::Thrown) => formatter.write_str("thrown"),
            Self::Format(ProjectileFormat::Beam) => formatter.write_str("beam"),
            Self::Format(ProjectileFormat::Object) => formatter.write_str("object"),
            Self::Format(ProjectileFormat::Lobbed) => formatter.write_str("lobbed"),
            Self::Layout(layout) => formatter.write_str(layout),
        }
    }
}

/// What the records of a table of projectiles are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectileFormat {
    /// Weapons thrown by a hand.
    Thrown,
    /// Things that stretch from the place they leave.
    Beam,
    /// Things that keep their form.
    Object,
    /// Things that keep their form and fall on their way.
    Lobbed,
}
