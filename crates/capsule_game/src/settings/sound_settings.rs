use serde::{Deserialize, Serialize};

/// The highest volume, in percent.
const FULL: u8 = 100;
/// How much a step of the volume is, in percent.
const STEP: u8 = 10;

/// How loud the whole game is, whatever the save says of each kind of sound.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundSettings {
    /// Volume of everything, in percent.
    pub volume: u8,
}

impl Default for SoundSettings {
    fn default() -> Self {
        Self { volume: FULL }
    }
}

impl SoundSettings {
    /// The volume from 0 to 1.
    #[must_use]
    pub fn share(&self) -> f32 {
        f32::from(self.volume.min(FULL)) / f32::from(FULL)
    }

    /// Goes some steps louder, or quieter when they are negative.
    pub fn turn(&mut self, steps: i8) {
        let volume = i16::from(self.volume.min(FULL)) + i16::from(steps) * i16::from(STEP);
        self.volume = u8::try_from(volume.max(0)).unwrap_or(FULL).min(FULL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_volume_stays_between_nothing_and_everything() {
        let mut sound = SoundSettings::default();
        sound.turn(1);
        assert_eq!(sound.volume, 100);
        sound.turn(-3);
        assert_eq!((sound.volume, sound.share()), (70, 0.7));
        sound.turn(i8::MIN);
        assert_eq!((sound.volume, sound.share()), (0, 0.0));
        assert_eq!(SoundSettings { volume: u8::MAX }.share(), 1.0);
    }
}
