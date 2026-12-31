use serde::Deserialize;
use toml::Table;

use super::ProjectileTable;
use crate::definition::audio::SoundName;
use crate::import::layout::ShotRecord;

/// What a borg shoots, in the tables of the disc.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectileBinding {
    /// The table.
    pub table: ProjectileTable,
    /// Table of the region that its layout reads where it names none.
    #[serde(default)]
    pub reads: Option<String>,
    /// Records that leave together, for each shot in turn.
    pub volleys: Vec<Vec<ShotRecord>>,
    /// Ammunition it takes, when it is not the one of its name.
    #[serde(default)]
    pub ammunition: Option<String>,
    /// Whether it takes no ammunition, although there is one with its name.
    #[serde(default)]
    pub is_free: bool,
    /// Whether each volley leaves by its own name and takes the ammunition then, instead of each one in turn.
    #[serde(default)]
    pub apart: bool,
    /// Whether the first volley whose parts are all on the body leaves each time, instead of each one in turn.
    #[serde(default)]
    pub first_there: bool,
    /// Whether the volley that leaves is the one of the shots left, the first one being the last shot, instead of each one
    /// in turn.
    #[serde(default)]
    pub is_counted: bool,
    /// Name of what takes its place when the unit plays the mirror of its pose, if anything does.
    #[serde(default)]
    pub mirrored: Option<String>,
    /// Parts of the body the shots leave from, in the order of the records, if they do not leave from a joint.
    #[serde(default)]
    pub from: Vec<String>,
    /// What is heard once when its records leave together, if anything is.
    #[serde(default)]
    pub sound: Option<SoundName>,
    /// Parts of the body that each shot is, in the order of the records, if they are parts of the body.
    #[serde(default)]
    pub takes: Vec<Vec<String>>,
    /// Whether what it takes from its ammunition comes back with the shots.
    #[serde(default)]
    pub gives_back: bool,
    /// What the borg changes in the definition the table gives.
    #[serde(default)]
    pub changes: Table,
}
