use capsule_content::definition::audio::SoundName;
use glam::Vec3;

use crate::unit::{UnitId, UnitSound};

/// Something to hear in a battle, which the units do not feel.
#[derive(Debug, Clone, PartialEq)]
pub struct BattleSound {
    /// The unit that makes it, or nothing when nobody does.
    pub unit: Option<UnitId>,
    /// Where it is made, or nothing when it is as loud everywhere.
    pub position: Option<Vec3>,
    /// What it is.
    pub sound: UnitSound,
}

impl BattleSound {
    /// A sound that is as loud everywhere.
    pub(super) fn everywhere(sound: SoundName) -> Self {
        Self {
            unit: None,
            position: None,
            sound: UnitSound::Played {
                sound,
                is_near: false,
            },
        }
    }
}
