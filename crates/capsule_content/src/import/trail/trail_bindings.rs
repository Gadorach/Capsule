use std::collections::BTreeMap;

use serde::Deserialize;

use super::{ShownTrails, TrailCall};
use crate::asset::PictureReference;
use crate::definition::trail::TrailBlend;
use crate::import::BorgKind;

/// What the disc keeps in no table about the trails of the weapons.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrailBindings {
    /// The picture that shows them.
    pub picture: PictureReference,
    /// Number of the ways to show them with it.
    pub pictures: u32,
    /// Places on the picture for each way.
    pub rows: u32,
    /// Ways to mix them, by number.
    pub blends: BTreeMap<String, TrailBlend>,
    /// Position of the first colour of the borgs that changes the colour of all of them.
    pub first_tint: usize,
    /// Trails that take the place of each other while the body of their borg is mirrored, by number.
    #[serde(default)]
    pub sides: Vec<[u32; 2]>,
    /// What the scripts of the borgs ask for when trails start and end.
    pub calls: Vec<TrailCall>,
    /// Those that no script asks for, which the screens show.
    #[serde(default)]
    pub shown: Vec<ShownTrails>,
}

impl TrailBindings {
    /// The trail that takes the place of another one while the body of its borg is mirrored.
    pub(in crate::import) fn other_side(&self, record: u32) -> Option<u32> {
        self.sides.iter().find_map(|&[first, second]| match record {
            _ if record == first => Some(second),
            _ if record == second => Some(first),
            _ => None,
        })
    }

    /// What the scripts of a borg ask for.
    pub(in crate::import) fn calls_of(&self, borg: BorgKind) -> Vec<TrailCall> {
        let calls = self.calls.iter().filter(|call| call.borgs.contains(&borg));
        calls.cloned().collect()
    }

    /// Numbers of the trails of a borg that no script asks for.
    pub(in crate::import) fn shown_of(&self, borg: BorgKind) -> impl Iterator<Item = u32> {
        let shown = self.shown.iter().filter(move |shown| shown.borgs.contains(&borg));
        shown.flat_map(|shown| shown.trails.iter().copied())
    }
}
