use capsule_audio::mixer::Levels;
use clap::Args;
use clap::builder::RangedU64ValueParser;

/// The highest volume, in percent.
const FULL_VOLUME: u8 = 100;

/// How loud the game is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Args)]
pub struct AudioOptions {
    /// Volume of everything, in percent.
    #[arg(long, env = "CAPSULE_VOLUME", value_name = "PERCENT", default_value_t = FULL_VOLUME, value_parser = percent())]
    pub volume: u8,
    /// Volume of the music, in percent.
    #[arg(long, env = "CAPSULE_MUSIC_VOLUME", value_name = "PERCENT", default_value_t = FULL_VOLUME, value_parser = percent())]
    pub music_volume: u8,
    /// Volume of the voices, in percent.
    #[arg(long, env = "CAPSULE_VOICE_VOLUME", value_name = "PERCENT", default_value_t = FULL_VOLUME, value_parser = percent())]
    pub voice_volume: u8,
    /// Volume of the short sounds, in percent.
    #[arg(long, env = "CAPSULE_EFFECT_VOLUME", value_name = "PERCENT", default_value_t = FULL_VOLUME, value_parser = percent())]
    pub effect_volume: u8,
    /// Play without any sound.
    #[arg(long, env = "CAPSULE_MUTE")]
    pub mute: bool,
}

impl AudioOptions {
    /// How loud each kind of sound is, or nothing when the game is silent.
    pub fn levels(&self) -> Option<Levels> {
        let share = |percent: u8| f32::from(percent) / f32::from(FULL_VOLUME);
        (!self.mute).then(|| Levels {
            master: share(self.volume),
            music: share(self.music_volume),
            voices: share(self.voice_volume),
            effects: share(self.effect_volume),
        })
    }
}

fn percent() -> RangedU64ValueParser<u8> {
    RangedU64ValueParser::new().range(..=u64::from(FULL_VOLUME))
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::command::CommandLine;

    fn levels(arguments: &[&str]) -> Option<[f32; 2]> {
        let line = CommandLine::try_parse_from(["capsule"].iter().chain(arguments)).ok()?;
        let levels = line.play.audio.levels()?;
        Some([levels.master, levels.music])
    }

    #[test]
    fn volumes_are_percentages() {
        assert_eq!(levels(&[]), Some([1.0, 1.0]));
        assert_eq!(
            levels(&["--volume", "50", "--music-volume", "0"]),
            Some([0.5, 0.0])
        );
        assert_eq!(levels(&["--volume", "101"]), None);
        assert_eq!(levels(&["--mute"]), None);
    }
}
