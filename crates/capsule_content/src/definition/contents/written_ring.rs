use capsule_model::scene::RingShape;
use serde::{Deserialize, Serialize};

use crate::definition::common::{DefinitionId, LocalisedText};

/// Something written around a ring, as many times as there is room for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WrittenRing {
    /// How it is written.
    pub style: DefinitionId,
    /// What it says.
    pub words: LocalisedText,
    /// From the middle of the ring to the words, in units.
    pub radius: u32,
    /// Least room between the words and themselves again, in units.
    pub gap: u32,
    /// What the colours of the words are multiplied by outside the ring, at their top then at their bottom.
    #[serde(default = "own_colours", skip_serializing_if = "are_own")]
    pub outside: [[u8; 3]; 2],
    /// The same inside the ring, where its far side shows them the wrong way round.
    #[serde(default = "own_colours", skip_serializing_if = "are_own")]
    pub inside: [[u8; 3]; 2],
}

const fn own_colours() -> [[u8; 3]; 2] {
    [[u8::MAX; 3]; 2]
}

fn are_own(colours: &[[u8; 3]; 2]) -> bool {
    *colours == own_colours()
}

impl WrittenRing {
    /// The ring that the words go around.
    #[must_use]
    pub const fn shape(&self) -> RingShape {
        RingShape {
            radius: self.radius,
            gap: self.gap,
            outside: self.outside,
            inside: self.inside,
        }
    }
}
