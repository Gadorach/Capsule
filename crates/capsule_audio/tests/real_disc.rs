//! Decodes the sounds of the discs named by `CAPSULE_TEST_DISCS`, separated like `PATH`.

use std::sync::Arc;

use capsule_audio::bank::SampleBank;
use capsule_audio::stream::{Frame, SoundStream, open_recording};
use capsule_disc::archive::{AfsArchive, UnnamedArchive};
use capsule_disc::image::DiscImage;

const DISCS_VARIABLE: &str = "CAPSULE_TEST_DISCS";
/// Start of the name of the archive of the music and the voices, whose end depends on the region.
const RECORDINGS: &str = "poq_adx";
/// Number of recordings, films coming after them.
const RECORDING_COUNT: usize = 2113;
/// Number of recordings that are music, in two channels.
const MUSIC_COUNT: usize = 33;
/// Bytes read of each recording, which are enough for more than a second.
const START_LENGTH: u64 = 0x10000;
const BANKS: [&str; 3] = ["snd_com01", "snd_com02", "snd_com03"];
const RATE: u32 = 44_100;
/// Seconds no short sound reaches.
const LONGEST_EFFECT: usize = 30;

fn discs() -> Vec<DiscImage> {
    let discs = std::env::var_os(DISCS_VARIABLE).unwrap_or_default();
    std::env::split_paths(&discs)
        .filter(|disc| !disc.as_os_str().is_empty())
        .map(|disc| DiscImage::open(&disc).expect("a disc"))
        .collect()
}

/// The frames of a sound, or those of its first seconds when it repeats.
fn frames(stream: &mut dyn SoundStream, limit: usize) -> Vec<Frame> {
    let mut frames = Vec::new();
    while frames.len() < limit {
        let known = frames.len();
        stream.decode(&mut frames);
        if frames.len() == known {
            break;
        }
    }
    frames
}

#[test]
fn every_recording_can_be_played() {
    for image in discs() {
        let archive = image
            .files()
            .iter()
            .find(|file| file.name.starts_with(RECORDINGS));
        let name = &archive.expect("the archive of the recordings").name;
        let archive = UnnamedArchive::open(&image, name).expect("an archive");
        for (number, entry) in archive.entries()[..RECORDING_COUNT].iter().enumerate() {
            let start = image.read(entry.offset, entry.size.min(START_LENGTH));
            let start: Arc<[u8]> = start.expect("the disc is whole").into();
            let mut stream = open_recording(start, None).expect("a recording");
            assert_eq!(stream.rate(), RATE, "{}", entry.name);
            assert_eq!(stream.is_mono(), number >= MUSIC_COUNT, "{}", entry.name);
            let frames = frames(stream.as_mut(), RATE as usize / 10);
            assert!(!frames.is_empty(), "{}", entry.name);
            assert!(frames.as_flattened().iter().all(|side| side.abs() <= 1.0));
        }
    }
}

#[test]
fn every_short_sound_can_be_played() {
    for image in discs() {
        let archive = AfsArchive::open(&image, "afs_data.afs").expect("an archive");
        let read = |name: String| {
            let entry = archive.entry(&name).expect("a file of the disc");
            image.read(entry.offset, entry.size).expect("the disc is whole")
        };
        for name in BANKS {
            let description = read(format!("{name}.chd"));
            let bank = SampleBank::parse(&description, read(format!("{name}.dpk")).into()).expect("a bank");
            let mut count = 0;
            while let Ok(mut stream) = bank.open(count) {
                let limit = LONGEST_EFFECT * RATE as usize;
                let frames = frames(&mut stream, limit);
                assert!(!frames.is_empty(), "{count} of {name}");
                count += 1;
            }
            assert!(count > 0, "{name}");
        }
    }
}
