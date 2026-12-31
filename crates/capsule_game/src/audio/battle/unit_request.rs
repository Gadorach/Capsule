use capsule_simulation::unit::UnitSound;

use super::{SoundPlace, UnitSpeaker};

/// Something a unit is heard doing.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitRequest {
    /// Position in the battle of the unit that makes the sound, if one does.
    pub unit: Option<usize>,
    /// How the sound is heard.
    pub place: SoundPlace,
    /// How it is heard when it is one of the near sounds.
    pub near_place: SoundPlace,
    /// Who speaks for the unit.
    pub speaker: UnitSpeaker,
    /// The sound.
    pub sound: UnitSound,
}
