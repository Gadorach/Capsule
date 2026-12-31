use super::track_decoder::{
    ANIMATION_LENGTH, ANIMATION_TRACKS, CONTINUES, OPERATION_CURVE, OPERATION_HOLD, OPERATION_LINEAR,
    OPERATION_SLOPE, PACKED_BITS, TRACK_CHANNEL, TRACK_KEYS, TRACK_NEXT, TRACK_SIZE, TRACK_START,
};
use super::{Interpolation, Keyframe, Track};
use crate::hsd::ArchiveWriter;

const ANIMATION_SIZE: usize = 0x10;
const TRACK_STRUCTURE_SIZE: usize = 0x14;

/// Writes the tracks of one thing, each with the number of what it changes, and tells where they are.
///
/// Nothing is written when none of them has a key.
pub(crate) fn encode_tracks(
    writer: &mut ArchiveWriter,
    length: f32,
    tracks: &[(u8, &Track)],
) -> Option<usize> {
    let tracks = tracks.iter().filter(|(_, track)| !track.keys.is_empty());
    let tracks: Vec<_> = tracks
        .map(|(channel, track)| encode_track(writer, *channel, track))
        .collect();
    let first = writer.chain(&tracks, TRACK_NEXT)?;
    let animation = encode_still(writer, length);
    writer.point(animation + ANIMATION_TRACKS, first);
    Some(animation)
}

/// Writes how long a movement without any key is, and tells where that is.
pub(crate) fn encode_still(writer: &mut ArchiveWriter, length: f32) -> usize {
    let animation = writer.structure(ANIMATION_SIZE);
    writer.set_numbers(animation + ANIMATION_LENGTH, &[length]);
    animation
}

/// Writes a track whose numbers are floats.
fn encode_track(writer: &mut ArchiveWriter, channel: u8, track: &Track) -> usize {
    let stream = encode_keys(&track.keys);
    let keys = writer.structure(stream.len());
    for (position, byte) in stream.iter().enumerate() {
        writer.set(keys + position, [*byte]);
    }
    let structure = writer.structure(TRACK_STRUCTURE_SIZE);
    let size = u32::try_from(stream.len()).unwrap_or(u32::MAX);
    writer.set(structure + TRACK_SIZE, size.to_be_bytes());
    // The first key is where the keys start, whichever frame it has.
    let start = track.keys.first().map_or(0.0, |key| 0.0 - whole_frame(key));
    writer.set_numbers(structure + TRACK_START, &[start]);
    writer.set(structure + TRACK_CHANNEL, [channel]);
    writer.point(structure + TRACK_KEYS, keys);
    structure
}

fn encode_keys(keys: &[Keyframe]) -> Vec<u8> {
    let mut stream = Vec::new();
    for (position, key) in keys.iter().enumerate() {
        let next = keys.get(position + 1);
        // The files of the game wait after the last key as well, for no time.
        let wait = next.map_or(0.0, |next| (whole_frame(next) - whole_frame(key)).max(0.0));
        let operation = match key.interpolation {
            Interpolation::Hold => OPERATION_HOLD,
            Interpolation::Linear => OPERATION_LINEAR,
            Interpolation::Curve => OPERATION_CURVE,
        };
        let is_curved = operation == OPERATION_CURVE;
        if is_curved || (position > 0 && key.arriving != 0.0) {
            stream.push(OPERATION_CURVE);
            stream.extend(key.value.to_le_bytes());
            stream.extend(key.arriving.to_le_bytes());
            if !is_curved {
                // The curve that ends there needs a key of its own, at the same moment.
                extend_packed(&mut stream, 0);
            }
        }
        if !is_curved {
            stream.push(operation);
            stream.extend(key.value.to_le_bytes());
        }
        extend_packed(&mut stream, wait as u32);
        if next.is_some() && is_curved && key.leaving != key.arriving {
            stream.push(OPERATION_SLOPE);
            stream.extend(key.leaving.to_le_bytes());
        }
    }
    stream
}

/// Adds a number split in groups of seven bits, lowest first.
fn extend_packed(stream: &mut Vec<u8>, mut value: u32) {
    loop {
        let [low, ..] = value.to_le_bytes();
        value >>= PACKED_BITS;
        if value == 0 {
            stream.push(low & !CONTINUES);
            return;
        }
        stream.push(low | CONTINUES);
    }
}

/// The frame of a key, the file having whole ones only.
fn whole_frame(key: &Keyframe) -> f32 {
    key.frame.round()
}

#[cfg(test)]
mod tests {
    use super::super::track_decoder::{animation_length, decode_tracks};
    use super::*;
    use crate::hsd::{Archive, PublicSymbol};

    const CHANNEL: u8 = 5;

    fn read_again(track: &Track) -> Track {
        let mut writer = ArchiveWriter::default();
        let still = Track::default();
        assert_eq!(encode_tracks(&mut writer, 4.0, &[(CHANNEL, &still)]), None);
        let animation = encode_tracks(&mut writer, 300.0, &[(CHANNEL, &still), (CHANNEL, track)]);
        let symbol = PublicSymbol {
            name: "movement".to_owned(),
            offset: animation.expect("a track with keys"),
        };
        let file = writer
            .finish(std::slice::from_ref(&symbol))
            .expect("a small file");
        let archive = Archive::parse(&file).expect("a valid file");
        assert_eq!(animation_length(&archive, symbol.offset), Ok(300.0));
        let mut tracks = decode_tracks(&archive, symbol.offset).expect("valid tracks");
        assert_eq!((tracks.len(), tracks[0].0), (1, CHANNEL));
        tracks.remove(0).1
    }

    #[test]
    fn keys_are_the_same_once_they_are_written() {
        let key = |frame, value, slopes: [f32; 2], interpolation| Keyframe {
            frame,
            value,
            arriving: slopes[0],
            leaving: slopes[1],
            interpolation,
        };
        let track = Track {
            keys: vec![
                key(3.0, 1.0, [0.5; 2], Interpolation::Curve),
                key(10.0, -2.5, [1.0, -1.0], Interpolation::Curve),
                key(300.0, 4.0, [0.0; 2], Interpolation::Linear),
                key(301.0, 5.0, [0.0; 2], Interpolation::Hold),
            ],
        };
        assert_eq!(read_again(&track), track);
    }

    #[test]
    fn a_track_ends_with_a_wait_of_no_time() {
        for interpolation in [Interpolation::Hold, Interpolation::Linear, Interpolation::Curve] {
            let last = Keyframe {
                frame: 2.0,
                value: 1.0,
                arriving: 0.5,
                leaving: -0.5,
                interpolation,
            };
            let ending = encode_keys(&[last]).pop();
            assert_eq!(ending, Some(0), "{interpolation:?}");
        }
    }

    #[test]
    fn a_curve_arrives_as_it_did_on_a_key_that_is_not_one() {
        let key = |frame, interpolation| Keyframe {
            frame,
            value: frame,
            arriving: 2.0,
            leaving: 2.0,
            interpolation,
        };
        let track = Track {
            keys: vec![
                key(0.0, Interpolation::Curve),
                key(8.0, Interpolation::Hold),
                key(20.0, Interpolation::Linear),
            ],
        };
        let read = read_again(&track);
        for frame in 0..=20 {
            let frame = frame as f32;
            assert_eq!(read.sample(frame), track.sample(frame), "{frame}");
        }
    }
}
