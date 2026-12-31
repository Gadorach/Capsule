use serde::Deserialize;

use super::HeardCall;
use crate::definition::audio::SoundName;
use crate::definition::borg::sounds::BorgHum;
use crate::import::BorgKind;

/// What the disc keeps in no table about the sounds of the borgs.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BorgSoundBindings {
    /// Sound of a body thrown against the edge of the stage.
    pub rebound: SoundName,
    /// The one of the heavy families.
    pub heavy_rebound: SoundName,
    /// Families that are heavy.
    pub heavy_families: Vec<u32>,
    /// Sounds some borgs hold as long as they do something.
    pub hums: Vec<HumBinding>,
    /// Sounds some borgs hold as long as the power that an attack gives them lasts.
    pub powers: Vec<PowerBinding>,
    /// Sounds the scripts of some borgs ask their program for.
    pub calls: Vec<CallBinding>,
}

/// A sound the scripts of some borgs ask for in the same way.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallBinding {
    /// The borgs.
    pub borgs: Vec<BorgKind>,
    /// How they ask for it.
    pub heard: HeardCall,
}

/// A sound held in the same way by some borgs.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HumBinding {
    /// The borgs.
    pub borgs: Vec<BorgKind>,
    /// The sound.
    pub hum: BorgHum,
}

/// A sound held by some borgs as long as their power lasts.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerBinding {
    /// The borgs.
    pub borgs: Vec<BorgKind>,
    /// Name of the held sound.
    pub sound: String,
}

impl BorgSoundBindings {
    /// The sound of a borg thrown against the edge of the stage.
    pub(super) fn rebound_of(&self, borg: BorgKind) -> SoundName {
        if self.heavy_families.contains(&borg.family) {
            self.heavy_rebound.clone()
        } else {
            self.rebound.clone()
        }
    }

    /// The sounds a borg holds.
    pub(super) fn hums_of(&self, borg: BorgKind) -> Vec<BorgHum> {
        let hums = self.hums.iter().filter(|binding| binding.borgs.contains(&borg));
        hums.map(|binding| binding.hum.clone()).collect()
    }

    /// The sound a borg holds as long as its power lasts.
    pub(super) fn power_of(&self, borg: BorgKind) -> Option<String> {
        let mut powers = self.powers.iter();
        let power = powers.find(|binding| binding.borgs.contains(&borg))?;
        Some(power.sound.clone())
    }

    /// The sounds the scripts of a borg ask its program for.
    pub(in crate::import) fn heard_calls_of(&self, borg: BorgKind) -> Vec<HeardCall> {
        let calls = self.calls.iter().filter(|binding| binding.borgs.contains(&borg));
        calls.map(|binding| binding.heard.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{CallSound, ScriptCall};
    use super::*;

    const BINDINGS: &str = r#"
        rebound = "fall"
        heavy_rebound = "fall_heavy"
        heavy_families = [0x04, 0x0c]
        hums = [
            { borgs = ["pl0c00", "pl0c01"], hum = { sound = "treads", movement = { joint = 13, axis = [0, 0, 1], distance = 0.5 } } },
            { borgs = ["pl0c01"], hum = { sound = "cannon", roles = ["idle"] } },
        ]
        powers = [{ borgs = ["pl0c01"], sound = "power" }]
        calls = [
            { borgs = ["pl0c01"], heard = { number = 1, value = 2, sound = 9 } },
            { borgs = ["pl0c01"], heard = { number = 2, value = 0, restarts = "saw" } },
        ]
    "#;

    fn kind(family: u32, variant: u32) -> BorgKind {
        BorgKind { family, variant }
    }

    #[test]
    fn a_borg_has_the_sounds_that_name_it_and_the_rebound_of_its_family() {
        let bindings: BorgSoundBindings = toml::from_str(BINDINGS).expect("valid bindings");
        let hums = |variant| {
            let hums = bindings.hums_of(kind(0x0c, variant)).into_iter();
            hums.map(|hum| hum.sound).collect::<Vec<_>>()
        };
        assert_eq!(hums(0), ["treads"]);
        assert_eq!(hums(1), ["treads", "cannon"]);
        assert!(hums(2).is_empty());
        let power = |variant| bindings.power_of(kind(0x0c, variant));
        assert_eq!((power(0), power(1)), (None, Some("power".to_owned())));
        let calls = |variant| bindings.heard_calls_of(kind(0x0c, variant));
        let short = HeardCall {
            call: ScriptCall { number: 1, value: 2 },
            sound: CallSound::Sound(SoundName::Number(9)),
        };
        let held = HeardCall {
            call: ScriptCall { number: 2, value: 0 },
            sound: CallSound::Restarts("saw".to_owned()),
        };
        assert_eq!((calls(0), calls(1)), (Vec::new(), vec![short, held]));
        let rebound = |family| bindings.rebound_of(kind(family, 0));
        assert_eq!(rebound(0x0c), SoundName::Named("fall_heavy".to_owned()));
        assert_eq!(rebound(0), SoundName::Named("fall".to_owned()));
    }
}
