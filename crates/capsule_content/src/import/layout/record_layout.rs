use std::collections::BTreeMap;

use serde::Deserialize;
use toml::Table;

use super::carried::Carried;
use super::{LayoutReference, LayoutTable, ParticularConstants, ShotRecord};
use crate::layer::merge;

/// How the records of some tables of the disc become projectiles, or parts of the borgs.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RecordLayout {
    /// Layout it completes, if any: that one is read first.
    pub like: Option<String>,
    /// Tables that describe them.
    pub tables: Vec<LayoutTable>,
    /// What no table tells, as in the definition of what they describe.
    pub constants: Table,
    /// Jet that pushes them all, by its record, if there is one.
    pub jet: Option<u32>,
    /// Trails they all leave, by their records.
    pub trails: Vec<u32>,
    /// The same as the constants for some of them only, the last ones winning.
    pub particular: Vec<ParticularConstants>,
    /// Other projectiles they all refer to, by the path of the field that names them.
    pub others: BTreeMap<String, LayoutReference>,
}

impl RecordLayout {
    /// What no table tells about a shot.
    pub(super) fn constants_of(&self, shot: ShotRecord) -> Table {
        let mut constants = self.constants.clone();
        for particular in self.particular_to(shot) {
            merge(&mut constants, particular.constants.clone());
        }
        constants
    }

    /// What they all carry.
    pub(super) fn carried(&self) -> Carried {
        Carried {
            jet: self.jet,
            trails: self.trails.clone(),
        }
    }

    /// The other projectiles a shot refers to, by the path of the field that names them.
    pub(super) fn others_of(&self, shot: ShotRecord) -> impl Iterator<Item = (&String, &LayoutReference)> {
        let particular = self.particular_to(shot).flat_map(|particular| &particular.others);
        self.others.iter().chain(particular)
    }

    fn particular_to(&self, shot: ShotRecord) -> impl Iterator<Item = &ParticularConstants> {
        self.particular
            .iter()
            .filter(move |particular| particular.concern(shot))
    }
}
