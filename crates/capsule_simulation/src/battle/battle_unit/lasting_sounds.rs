use crate::unit::{UnitSound, UnitState};

/// The actions of a unit, by their numbers.
type Acts = (u32, Option<u32>);

/// Sounds the actions of a unit hold, which last while no time passes for it.
#[derive(Debug, Clone, Default)]
pub(super) struct LastingSounds {
    acts: Acts,
    sounds: Vec<UnitSound>,
}

impl LastingSounds {
    /// Remembers what the actions have asked for in a tick where time has passed.
    pub(super) fn note(&mut self, unit: &UnitState) {
        self.acts = acts(unit);
        let sounds = unit.sounds.iter();
        self.sounds = sounds
            .filter(|sound| matches!(sound, UnitSound::Held(_)))
            .cloned()
            .collect();
    }

    /// Makes them go on for one more tick, unless the unit does something else now.
    pub(super) fn go_on(&self, unit: &mut UnitState) {
        if self.acts == acts(unit) {
            unit.sounds.extend(self.sounds.iter().cloned());
        }
    }
}

fn acts(unit: &UnitState) -> Acts {
    (unit.body.act, unit.upper.as_ref().map(|upper| upper.act))
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::audio::SoundName;

    use super::*;

    fn charge() -> UnitSound {
        UnitSound::Held("charge".into())
    }

    /// A unit that has asked for a sound that lasts and for one that does not.
    fn noted() -> (LastingSounds, UnitState) {
        let step = UnitSound::Played {
            sound: SoundName::Number(1),
            is_near: false,
        };
        let mut unit = UnitState {
            sounds: vec![step, charge()],
            ..UnitState::default()
        };
        let mut lasting = LastingSounds::default();
        lasting.note(&unit);
        unit.sounds.clear();
        (lasting, unit)
    }

    #[test]
    fn only_what_is_held_goes_on() {
        let (lasting, mut unit) = noted();
        lasting.go_on(&mut unit);
        assert_eq!(unit.sounds, [charge()]);
    }

    #[test]
    fn another_action_ends_it() {
        let (lasting, mut unit) = noted();
        unit.body.act += 1;
        lasting.go_on(&mut unit);
        assert_eq!(unit.sounds, []);
    }
}
