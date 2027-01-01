//! The Vita decoder supplies YUV pictures directly to the GPU. Feed stereo
//! PCM through the existing mixer so the player's volume settings still apply.
use super::*;
use std::ffi::{CString, c_char};

unsafe extern "C" {
    fn movie_open(path: *const c_char, texture: u32) -> i32;
    fn movie_next() -> i32;
    fn movie_audio(samples: *mut i16, capacity: u32) -> i32;
    fn movie_close();
}

struct Player;
impl Drop for Player {
    fn drop(&mut self) {
        unsafe { movie_close() }
    }
}

pub(super) fn play(
    path: &str,
    pad: &mut Pad,
    ui: &mut Ui,
    audio: &mut Audio<'_>,
    limit: u64,
    fade: u32,
) -> Result<bool> {
    checkpoint!("Hardware movie: {path}");
    let name = CString::new(path)?;
    let (image, texture) = crate::render::Movie::hardware();
    let status = unsafe { movie_open(name.as_ptr(), texture) };
    ensure!(status == 0, "SceAvPlayer open {status:#x}");
    // Drop before the image and filename on every exit, including Start.
    let _player = Player;
    checkpoint!("Hardware movie: source accepted");
    let (channel, sound) = LiveSound::new(LiveFormat {
        rate: 48000,
        is_mono: false,
        lead: 1024,
    });
    audio.send(Cue::Music(PendingSound::ready(Box::new(sound)), 1.));
    let mut samples = [0i16; 4096];
    let mut pictures = 0;
    let mut sent = 0u64;
    let start = micros();
    let mut last = start;
    let mut first = None;
    let mut skipped = false;
    loop {
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(false);
        }
        if pad.pressed & START != 0 {
            skipped = true;
            break;
        }
        let status = unsafe { movie_next() };
        let now = micros();
        ensure!(status >= 0, "SceAvPlayer picture {status}");
        if status == 0 && pictures > 0 {
            break;
        }
        if status == 2 {
            if pictures == 0 {
                checkpoint!("Hardware movie: first picture after {} ms", (now - start) / 1000);
            }
            first.get_or_insert(now);
            last = now;
            pictures += 1;
        }
        ensure!(now - last < 3_000_000, "No new video for three seconds");
        if let Some(first) = first {
            let elapsed = now - first;
            if elapsed * 60 >= limit * 1_000_000 {
                break;
            }
            // Bound the decoder's lead to a few audio output buffers.
            while sent < elapsed * 48000 / 1_000_000 + 3072 {
                let n = unsafe { movie_audio(samples.as_mut_ptr(), samples.len() as u32) };
                ensure!(n >= 0, "Expected 48 kHz stereo AAC");
                if n == 0 {
                    break;
                }
                let frames = samples[..n as usize * 2]
                    .chunks_exact(2)
                    .map(|v| [f32::from(v[0]) / 32768., f32::from(v[1]) / 32768.])
                    .collect();
                let _ = channel.send(frames);
                sent += n as u64;
            }
        }
        ui.begin();
        if pictures > 0 {
            image.draw();
        } else {
            ui.overlay([0, 0, 0, 255]);
        }
        ui.finish();
    }
    checkpoint!(
        "Hardware movie: {pictures} pictures, {sent} samples, {} ms, skipped={skipped}",
        (micros() - start) / 1000
    );
    audio.fade_ticks(fade);
    for t in 1..=fade {
        pad.read();
        if pad.pressed & QUIT != 0 {
            return Ok(false);
        }
        ui.begin();
        if pictures > 0 {
            image.draw();
        }
        ui.overlay([0, 0, 0, (255 * t / fade) as u8]);
        ui.finish();
    }
    Ok(true)
}
