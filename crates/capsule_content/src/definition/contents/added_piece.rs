use capsule_model::scene::Filling;
use serde::{Deserialize, Serialize};

use super::{LayerPlace, ShownThing};
use crate::definition::common::left_out::{is_whole, is_wholly_whole};

/// Something on a screen that its script does not show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddedPiece {
    /// The layer it is on.
    pub layer: LayerPlace,
    /// Its rank among what the script shows on that layer, which is at 0, 1 and so on, or nothing to be over all of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<f32>,
    /// What it shows.
    pub shows: ShownThing,
    /// The piece it goes along with, if any, its own place being counted from the place of that one while it is there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<String>,
    /// Its place, or nothing for the one it has in its file, or for the one of the piece it goes along with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<[f32; 3]>,
    /// Its angles in degrees, or nothing for those it has in its file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<[f32; 3]>,
    /// Its size, or nothing for the one it has in its file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f32; 3]>,
    /// What its colours are multiplied by.
    #[serde(default = "own_colour", skip_serializing_if = "is_wholly_whole")]
    pub colour: [f32; 3],
    /// What its opacity is multiplied by.
    #[serde(default = "whole", skip_serializing_if = "is_whole")]
    pub opacity: f32,
    /// Whether it is never drawn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_hidden: bool,
    /// Position of the movement of its file that it plays again and again, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub movement: Option<usize>,
    /// How far it goes with the sides of a picture of another shape, across and upwards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<[f32; 2]>,
    /// How it takes the room of a picture of another shape, or nothing for the way of its layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<Filling>,
}

const fn own_colour() -> [f32; 3] {
    [1.0; 3]
}

const fn whole() -> f32 {
    1.0
}

impl AddedPiece {
    /// Something on a layer, as it is in its file.
    #[must_use]
    pub const fn new(layer: LayerPlace, shows: ShownThing) -> Self {
        Self {
            layer,
            order: None,
            shows,
            follows: None,
            place: None,
            turn: None,
            size: None,
            colour: own_colour(),
            opacity: whole(),
            is_hidden: false,
            movement: None,
            hold: None,
            fit: None,
        }
    }
}
