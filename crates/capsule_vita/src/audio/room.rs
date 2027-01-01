//! Plays decisions already made by the room clock. The loader and speaker
//! can fall behind or be unavailable without changing the next decision.
use super::*;
use crate::room::{Duel, Playback};
use capsule_audio::mixer::Speech;
use capsule_screen::board::SoundOrder;

impl Audio<'_> {
    pub(crate) fn play_room(&mut self, duel: &mut Duel) {
        if duel.hears {
            self.battle_sounds(&duel.scene);
        }
        for event in duel.playback() {
            match event {
                Playback::Clip {
                    file,
                    volume,
                    channel,
                } => {
                    if let Some(sound) = self.voices.as_ref().and_then(|v| v.request(&file)) {
                        self.send(Cue::Voice(Speech {
                            channel,
                            sound,
                            volume,
                        }));
                    }
                }
                Playback::Order(order) => match order {
                    SoundOrder::Effect(name) => {
                        self.effect(&name, 0, SoundPlace::everywhere());
                    }
                    SoundOrder::Hush => self.hush(true),
                    SoundOrder::Unhush => self.hush(false),
                    SoundOrder::EndVoices(ticks) => self.end_voices(ticks.try_into().unwrap_or_default()),
                    // The opening track was prepared before the first tick.
                    _ => (),
                },
            }
        }
    }
}

#[cfg(all(test, feature = "preview", not(target_os = "vita")))]
mod tests {
    use super::*;
    use crate::{game::Game, room};
    use anyhow::{Context, Result};
    use capsule_audio::mixer::Levels;

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn room_mixes_each_source_without_changing_the_session() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let mut game = Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let shelf = room::shelf(&mut game, |_| Ok(()))?;
        let (plan, seed) = room::plan(&game)?;
        let new_duel = || {
            Duel::open(
                &shelf,
                game.deploy(plan.clone(), seed, true)?,
                0,
                room::SEED,
                room::arguments()?,
            )
        };
        let mut silent = new_duel()?;
        let mut played = new_duel()?;
        let lib = &game.library;
        let mut pair = room::local::Pair::new(&game)?;
        std::thread::scope(|scope| -> Result<()> {
            let mut audio = Audio::new(lib, None);
            audio.mixer = SoundMixer::new(48000, true);
            audio.music(lib, played.music().context("Opening music")?, 1.);
            audio.enable_voices(scope, lib);
            let mut audible = [0; 3];
            for tick in 1..=room::TICKS {
                let [a, b] = pair.next(tick)?;
                assert!(silent.advance(a)?.is_none());
                assert!(played.advance(b)?.is_none());
                audio.play_room(&mut played);
                assert_eq!(silent.digest(), played.digest(), "tick {tick}");
                // Isolate one bus per tick. The other tracks must continue
                // advancing while muted, including during the pause.
                let bus = tick as usize % 3;
                audio.mixer.set_levels(Levels {
                    music: f32::from(bus == 0),
                    effects: f32::from(bus == 1),
                    voices: f32::from(bus == 2),
                    ..Default::default()
                });
                let mut frames = [[0.; 2]; 800];
                audio.render_samples(&mut frames);
                assert!(frames.iter().flatten().all(|sample| sample.is_finite()));
                let heard = frames.iter().flatten().any(|sample| sample.abs() > 0.0001);
                audible[bus] += usize::from(heard);
                if bus == 2 && (275..285).contains(&tick) {
                    assert!(!heard, "Voice continued through pause at {tick}");
                }
            }
            eprintln!("Audible ticks [music, effects, voices]: {audible:?}");
            assert!(audible.into_iter().all(|count| count > 5));
            Ok(())
        })
    }
}
