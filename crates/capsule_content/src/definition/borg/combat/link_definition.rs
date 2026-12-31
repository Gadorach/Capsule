use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ProjectilePiece;
use crate::asset::PictureReference;

/// What is seen between a unit and something it has shot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkDefinition {
    /// Piece that shows it, along its Z axis from the unit to the projectile.
    pub picture: PictureReference,
    /// Length of that piece.
    pub piece_length: f32,
    /// Where it starts, relative to the joint, or nothing for the place the projectile leaves from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<[f32; 3]>,
    /// Pieces that are at its ends, by name: where the projectile is, or where each of its straight stretches starts for
    /// those that are at its tail.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ends: BTreeMap<String, ProjectilePiece>,
}
