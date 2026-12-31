use serde::Deserialize;

/// A chain of joints of a borg, in the tables of the disc.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChainBinding {
    /// How it swings, by the name of its kind.
    pub kind: String,
    /// Table of its joints.
    pub table: String,
    /// Its first joint there.
    #[serde(default)]
    pub first: u32,
    /// Number of its joints.
    pub joints: u32,
    /// Height above the ground that it keeps, or nothing when the ground does not stop it.
    #[serde(default)]
    pub clearance: Option<f32>,
    /// The balls it stays out of.
    #[serde(default)]
    pub balls: Option<GuardBinding>,
    /// The walls it stays out of.
    #[serde(default)]
    pub walls: Option<GuardBinding>,
}

/// What a chain of joints stays out of, in the tables of the disc.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardBinding {
    /// Table of the lists.
    pub table: String,
    /// The list there.
    #[serde(default)]
    pub record: u32,
}
