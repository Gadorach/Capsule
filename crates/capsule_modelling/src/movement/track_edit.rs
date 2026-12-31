use std::f32::consts::TAU;

use capsule_model::animation::{Interpolation, Keyframe, Track};

use super::Moment;

/// How far on each side the slope of a curve is measured, in frames.
const SLOPE_REACH: f32 = 1.0e-2;

/// Puts a value at a moment, in the place of the key that is there if there is one.
///
/// A key added on a curve without changing its value leaves the curve as it is.
pub(crate) fn put_key(track: &mut Track, frame: f32, value: f32) {
    if let Some(key) = find_key_mut(track, frame) {
        key.value = value;
        return;
    }
    let old = track.sample(frame);
    let next = track.keys.partition_point(|key| key.frame < frame);
    let before = next.checked_sub(1).and_then(|before| track.keys.get(before));
    let interpolation = before.or_else(|| track.keys.first()).map(|key| key.interpolation);
    let slope = slope(track, frame);
    let is_same = old.is_some_and(|old| (old - value).abs() <= f32::EPSILON * value.abs().max(1.0));
    track.keys.insert(
        next,
        Keyframe {
            frame,
            value,
            arriving: slope,
            leaving: slope,
            interpolation: interpolation.unwrap_or(Interpolation::Curve),
        },
    );
    if !is_same {
        shape_keys(track, |key| key.frame == frame);
    }
}

/// A key from which the value goes straight to the next one.
pub(crate) const fn line_key(frame: f32, value: f32) -> Keyframe {
    Keyframe {
        frame,
        value,
        arriving: 0.0,
        leaving: 0.0,
        interpolation: Interpolation::Linear,
    }
}

/// Makes a track end where it starts, with the same slope, the angles keeping the turns they have made.
pub(crate) fn close_track(track: &mut Track, length: f32, is_angle: bool) {
    let Some(first) = track.keys.first().copied() else {
        return;
    };
    let turns = track.sample(length).filter(|_| is_angle);
    let turns = turns.map_or(0.0, |last| ((last - first.value) / TAU).round() * TAU);
    put_key(track, length, first.value + turns);
    if let Some(last) = find_key_mut(track, length) {
        last.arriving = first.leaving;
    }
}

/// Gives numbers that go together keys at the same moments, without changing their values.
///
/// `rest` has the values of those that have no key.
pub(crate) fn align_tracks(tracks: &mut [Track], rest: &[f32]) {
    let Some(model) = tracks.iter().find(|track| !track.keys.is_empty()).cloned() else {
        return;
    };
    for (track, rest) in tracks.iter_mut().zip(rest) {
        if track.keys.is_empty() {
            let keys = model.keys.iter().map(|key| Keyframe {
                value: *rest,
                arriving: 0.0,
                leaving: 0.0,
                ..*key
            });
            track.keys = keys.collect();
        }
    }
    let frames: Vec<_> = tracks
        .iter()
        .flat_map(|track| track.keys.iter().map(|key| key.frame))
        .collect();
    for track in tracks {
        for frame in &frames {
            if find_key(track, *frame).is_none()
                && let Some(value) = track.sample(*frame)
            {
                put_key(track, *frame, value);
            }
        }
    }
}

/// Takes the key of a moment away, and gives it.
pub(crate) fn drop_key(track: &mut Track, frame: f32) -> Option<Keyframe> {
    let position = track.keys.iter().position(|key| is_at(key, frame))?;
    Some(track.keys.remove(position))
}

/// The key of a moment.
pub(super) fn find_key(track: &Track, frame: f32) -> Option<&Keyframe> {
    track.keys.iter().find(|key| is_at(key, frame))
}

/// The key of a moment, to change it.
pub(super) fn find_key_mut(track: &mut Track, frame: f32) -> Option<&mut Keyframe> {
    track.keys.iter_mut().find(|key| is_at(key, frame))
}

/// Gives keys the slopes that make their curve smooth, without going past them.
pub(crate) fn shape_keys(track: &mut Track, wants: impl Fn(&Keyframe) -> bool) {
    let slopes: Vec<_> = (0..track.keys.len())
        .map(|position| smooth_slope(track, position))
        .collect();
    for (key, slope) in track.keys.iter_mut().zip(slopes) {
        if wants(key) {
            (key.arriving, key.leaving) = (slope, slope);
        }
    }
}

/// The slope of a key between its neighbours, which is flat at the first one, at the last one and at the summits.
fn smooth_slope(track: &Track, position: usize) -> f32 {
    let neighbour = |position: Option<usize>| position.and_then(|position| track.keys.get(position));
    let own = track.keys[position];
    let neighbours = neighbour(position.checked_sub(1)).zip(neighbour(position.checked_add(1)));
    let Some((before, after)) = neighbours else {
        return 0.0;
    };
    if (own.value - before.value) * (after.value - own.value) <= 0.0 {
        return 0.0;
    }
    (after.value - before.value) / (after.frame - before.frame)
}

/// The slope of a track at a moment.
fn slope(track: &Track, frame: f32) -> f32 {
    let value = |frame| track.sample(frame).unwrap_or_default();
    (value(frame + SLOPE_REACH) - value(frame - SLOPE_REACH)) / (SLOPE_REACH * 2.0)
}

fn is_at(key: &Keyframe, frame: f32) -> bool {
    Moment(key.frame).is_at(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn curve() -> Track {
        let key = |frame, value, slope| Keyframe {
            frame,
            value,
            arriving: slope,
            leaving: slope,
            interpolation: Interpolation::Curve,
        };
        Track {
            keys: vec![key(0.0, 0.0, 1.0), key(10.0, 4.0, -0.5)],
        }
    }

    #[test]
    fn a_key_added_on_a_curve_leaves_it_as_it_is() {
        let before = curve();
        let mut after = curve();
        let value = before.sample(4.0).expect("a value");
        put_key(&mut after, 4.0, value);
        assert_eq!(after.keys.len(), 3);
        for frame in [1.0, 3.5, 4.0, 6.0, 9.0] {
            let [before, after] = [&before, &after].map(|track| track.sample(frame).expect("a value"));
            assert!((before - after).abs() < 1e-2, "{frame}: {before} {after}");
        }
    }

    #[test]
    fn a_key_takes_the_place_of_the_one_that_is_there() {
        let mut track = curve();
        put_key(&mut track, 10.0, 7.0);
        assert_eq!(
            track.keys.iter().map(|key| key.value).collect::<Vec<_>>(),
            [0.0, 7.0]
        );
        assert_eq!(drop_key(&mut track, 10.0).map(|key| key.value), Some(7.0));
        assert_eq!(drop_key(&mut track, 5.0), None);
        let mut empty = Track::default();
        put_key(&mut empty, 3.0, 2.0);
        assert_eq!(empty.sample(9.0), Some(2.0));
    }

    #[test]
    fn a_track_ends_where_it_starts() {
        let mut track = curve();
        close_track(&mut track, 20.0, false);
        let last = track.keys[2];
        assert_eq!((last.frame, last.value, last.arriving), (20.0, 0.0, 1.0));
        let mut turned = Track {
            keys: vec![line_key(0.0, 0.5), line_key(10.0, 6.5)],
        };
        close_track(&mut turned, 10.0, true);
        assert!((turned.keys[1].value - 0.5 - TAU).abs() < 1e-5);
        assert_eq!(turned.keys.len(), 2);
    }

    #[test]
    fn numbers_that_go_together_have_their_keys_at_the_same_moments() {
        let line = Track {
            keys: vec![line_key(0.0, 1.0), line_key(4.0, 0.0)],
        };
        let mut tracks = [curve(), Track::default(), line.clone()];
        let before = tracks.clone();
        align_tracks(&mut tracks, &[9.0, 0.25, 9.0]);
        for track in &tracks {
            let frames: Vec<_> = track.keys.iter().map(|key| key.frame).collect();
            assert_eq!(frames, [0.0, 4.0, 10.0]);
        }
        for frame in [0.0, 2.0, 7.0, 10.0] {
            let values = tracks
                .each_ref()
                .map(|track| track.sample(frame).expect("a value"));
            let old = before.each_ref().map(|track| track.sample(frame).unwrap_or(0.25));
            assert!(values.iter().zip(old).all(|(new, old)| (new - old).abs() < 1e-2));
        }
        let mut still = [Track::default(), Track::default()];
        align_tracks(&mut still, &[1.0, 1.0]);
        assert_eq!(still, [Track::default(), Track::default()]);
    }

    #[test]
    fn a_smooth_curve_is_flat_at_its_summits() {
        let mut track = curve();
        put_key(&mut track, 5.0, 2.0);
        put_key(&mut track, 15.0, 1.0);
        shape_keys(&mut track, |_| true);
        let slopes: Vec<_> = track.keys.iter().map(|key| key.leaving).collect();
        assert_eq!(slopes, [0.0, 0.4, 0.0, 0.0]);
    }
}
