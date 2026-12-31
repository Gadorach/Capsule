use std::collections::BTreeSet;

use super::KeyOwner;
use crate::document::ModelDocument;

/// The part whose movement takes copied keys.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeyTarget {
    /// The joint or the material that takes the keys of a single one, if any does.
    pub owner: Option<KeyOwner>,
    /// How many joints the part has.
    pub joints: usize,
    /// The materials of its surfaces.
    pub materials: BTreeSet<usize>,
}

impl KeyTarget {
    /// The part of a model, nothing of it taking the keys rather than the rest.
    #[must_use]
    pub fn part(document: &ModelDocument, part: usize) -> Self {
        Self {
            owner: None,
            joints: document.parts.get(part).map_or(0, |part| part.joints.len()),
            materials: document.materials_of(part),
        }
    }
}
