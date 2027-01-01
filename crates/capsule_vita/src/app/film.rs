//! Stream the disc movies using Capsule's MPEG and ADX decoders. Keep only
//! three packets ahead of the display and one reusable texture in GL.
use super::*;
use crate::audio::{Audio, Cue};
use capsule_audio::{
    adx::AdxFeed,
    mixer::PendingSound,
    stream::{Frame as Sample, LiveFormat, LiveSound},
};
use capsule_film::{
    FilmPart, FilmReader,
    picture::{FilmPicture, PictureRate},
};
use std::{io::BufReader, sync::mpsc};
#[cfg(target_os = "vita")]
mod hardware;

enum Packet {
    Picture(FilmPicture, PictureRate),
    Audio(Vec<Sample>, u32, bool),
}

fn decode(game: &Game, name: &str, sender: &mpsc::SyncSender<Result<Packet>>) -> Result<()> {
    let id = name.parse::<capsule_content::definition::common::DefinitionId>()?;
    let file = &game.library.films.get(&id).context("Unknown disc movie")?.file;
    let mut reader = FilmReader::new(BufReader::with_capacity(
        256 * 1024,
        game.library.assets.open(file)?,
    ));
    let mut sound = AdxFeed::default();
    while let Some(part) = reader.next_part()? {
        let packet = match part {
            FilmPart::Picture(picture) => {
                Packet::Picture(picture, reader.rate().context("Movie frame rate")?)
            }
            FilmPart::Sound(bytes) => {
                let frames = sound.push(&bytes)?;
                if frames.is_empty() {
                    continue;
                }
                let h = sound.header().context("Movie audio header")?;
                Packet::Audio(frames, h.rate, h.channels == 1)
            }
        };
        if sender.send(Ok(packet)).is_err() {
            break;
        }
    }
    Ok(())
}

#[derive(Default)]
struct Sound {
    waiting: std::collections::VecDeque<Sample>,
    sent: u64,
    channel: Option<mpsc::Sender<Vec<Sample>>>,
    rate: u32,
    mono: bool,
}
impl Sound {
    fn give(&mut self, audio: &mut Audio<'_>, tick: u64) {
        if self.waiting.is_empty() {
            return;
        }
        let rate = self.rate;
        let channel = self.channel.get_or_insert_with(|| {
            let (sender, sound) = LiveSound::new(LiveFormat {
                rate,
                is_mono: self.mono,
                lead: rate as usize / 10,
            });
            audio.send(Cue::Music(PendingSound::ready(Box::new(sound)), 1.));
            sender
        });
        // Match desktop's six-tick audio lead. A slow video decoder then
        // stalls the sound with the picture instead of drifting ahead.
        let wanted = (tick + 6) * u64::from(rate) / 60;
        let count = (wanted.saturating_sub(self.sent) as usize).min(self.waiting.len());
        if count > 0 {
            let _ = channel.send(self.waiting.drain(..count).collect());
            self.sent += count as u64;
        }
    }
}

struct Playback {
    packets: mpsc::Receiver<Result<Packet>>,
    sound: Sound,
    image: crate::render::Movie,
    rate: Option<PictureRate>,
    pictures: u64,
}
impl Playback {
    fn advance(&mut self, tick: u64) -> Result<bool> {
        let wanted = self.rate.map_or(0, |rate| rate.picture_at(tick, 60));
        while self.pictures <= wanted {
            let Ok(part) = self.packets.recv() else {
                ensure!(self.pictures > 0, "Empty movie");
                return Ok(false);
            };
            match part? {
                Packet::Picture(picture, rate) => {
                    self.image.update(&picture)?;
                    self.rate = Some(rate);
                    self.pictures += 1;
                }
                Packet::Audio(frames, rate, mono) => {
                    self.sound.rate = rate;
                    self.sound.mono = mono;
                    self.sound.waiting.extend(frames);
                    ensure!(
                        self.sound.waiting.len() <= rate as usize * 5,
                        "Movie audio too far ahead"
                    );
                }
            }
        }
        Ok(true)
    }

    fn play(
        &mut self,
        pad: &mut Pad,
        ui: &mut Ui,
        audio: &mut Audio<'_>,
        limit: u64,
        fade: u32,
    ) -> Result<bool> {
        let mut skipped = false;
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        let mut audible = false;
        for tick in 0..limit {
            pad.read();
            if pad.pressed & QUIT != 0 {
                return Ok(false);
            }
            if pad.pressed & START != 0 {
                skipped = true;
                break;
            }
            if !self.advance(tick)? {
                break;
            }
            self.sound.give(audio, tick);
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            {
                let mut frames = [[0.; 2]; 800];
                audio.render_samples(&mut frames);
                audible |= frames.as_flattened().iter().any(|sample| sample.abs() > 0.0001);
            }
            ui.begin();
            self.image.draw();
            #[cfg(all(feature = "preview", not(target_os = "vita")))]
            if [200, 750, 1500, 2500].contains(&tick)
                && matches!(
                    std::env::var("CAPSULE_CAPTURE").as_deref(),
                    Ok("film" | "prologue")
                )
            {
                screenshot(ui, &format!("film-{tick}.ppm"))?;
            }
            ui.finish();
        }
        checkpoint!(
            "Movie: {} pictures, {} audio frames, skipped={skipped}",
            self.pictures,
            self.sound.sent
        );
        #[cfg(all(feature = "preview", not(target_os = "vita")))]
        if matches!(
            std::env::var("CAPSULE_CAPTURE").as_deref(),
            Ok("film" | "prologue")
        ) {
            if skipped {
                ensure!(self.pictures < 30, "Start did not skip movie");
            } else {
                let ending = std::env::var("CAPSULE_CAPTURE").as_deref() == Ok("film");
                ensure!(
                    if ending {
                        self.pictures == 1400
                    } else {
                        self.pictures == 2473
                    },
                    "Incomplete movie"
                );
                ensure!(self.sound.sent > 1000000 && audible, "Missing movie audio");
            }
        }
        audio.fade_ticks(fade);
        for t in 1..=fade {
            pad.read();
            if pad.pressed & QUIT != 0 {
                return Ok(false);
            }
            ui.begin();
            self.image.draw();
            ui.overlay([0, 0, 0, (255 * t / fade) as u8]);
            ui.finish();
        }
        Ok(true)
    }
}

pub(super) fn ending(game: &Game, pad: &mut Pad, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<bool> {
    show(
        game,
        pad,
        ui,
        audio,
        include_str!("../../../../content/definitions/screens/ending.toml"),
    )
}

pub(super) fn opening(game: &Game, pad: &mut Pad, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<bool> {
    show(
        game,
        pad,
        ui,
        audio,
        include_str!("../../../../content/definitions/screens/opening_film.toml"),
    )
}

fn show(game: &Game, pad: &mut Pad, ui: &mut Ui, audio: &mut Audio<'_>, source: &str) -> Result<bool> {
    #[derive(serde::Deserialize)]
    struct Screen {
        values: Settings,
    }
    #[derive(serde::Deserialize)]
    struct Settings {
        film: String,
        limit: u64,
        fade: u32,
    }
    let Settings { film, limit, fade } = toml::from_str::<Screen>(source)?.values;
    #[cfg(target_os = "vita")]
    {
        let edition = game.library.assets.disc().image.game_id();
        let path = format!("ux0:data/capsule/movies/{edition}/{film}.mp4");
        if matches!(film.as_str(), "opening" | "ending") && Path::new(&path).is_file() {
            match hardware::play(&path, pad, ui, audio, limit, fade) {
                Ok(result) => return Ok(result),
                Err(e) => {
                    checkpoint!("Hardware movie failed: {e:#}; reverting to disc");
                    audio.fade();
                }
            }
        }
    }
    std::thread::scope(|scope| {
        let (sender, packets) = mpsc::sync_channel(3);
        std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn_scoped(scope, move || {
                if let Err(e) = decode(game, &film, &sender) {
                    let _ = sender.send(Err(e));
                }
            })?;
        // Dropping the receiver on Start also unblocks a full decoder queue
        // before the scope joins the worker.
        let mut player = Playback {
            packets,
            sound: Sound::default(),
            image: Default::default(),
            rate: None,
            pictures: 0,
        };
        player.play(pad, ui, audio, limit, fade)
    })
}

#[cfg(all(feature = "preview", not(target_os = "vita")))]
pub(super) fn exercise(game: &Game, ui: &mut Ui, audio: &mut Audio<'_>) -> Result<()> {
    for skip in [false, true] {
        let mut script = std::collections::VecDeque::from(vec![0; 3100]);
        if skip {
            script[24] = START;
        }
        let mut pad = Pad {
            script: Some(script),
            ..Default::default()
        };
        ensure!(ending(game, &mut pad, ui, audio)?, "Movie quit unexpectedly");
    }
    Ok(())
}
