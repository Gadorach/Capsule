use super::{Interpolation, Keyframe};

/// The changes of one number over a clip, keys in chronological order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Track {
    /// Keys of the track.
    pub keys: Vec<Keyframe>,
}

impl Track {
    /// Value at `frame`, or `None` when the track has no key.
    #[must_use]
    pub fn sample(&self, frame: f32) -> Option<f32> {
        let following = self.keys.partition_point(|key| key.frame <= frame);
        let Some(end) = self.keys.get(following) else {
            return self.keys.last().map(|key| key.value);
        };
        let Some(start) = following.checked_sub(1).map(|index| &self.keys[index]) else {
            return Some(end.value);
        };
        let duration = end.frame - start.frame;
        let progress = (frame - start.frame) / duration;
        Some(match start.interpolation {
            Interpolation::Hold => start.value,
            Interpolation::Linear => start.value + (end.value - start.value) * progress,
            Interpolation::Curve => curve(start, end, duration, progress),
        })
    }
}

/// Cubic Hermite curve between two keys.
fn curve(start: &Keyframe, end: &Keyframe, duration: f32, progress: f32) -> f32 {
    let squared = progress * progress;
    let cubed = squared * progress;
    let end_weight = 3.0 * squared - 2.0 * cubed;
    (1.0 - end_weight) * start.value
        + end_weight * end.value
        + (cubed - 2.0 * squared + progress) * duration * start.leaving
        + (cubed - squared) * duration * end.arriving
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(frame: f32, value: f32, interpolation: Interpolation) -> Keyframe {
        Keyframe {
            frame,
            value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation,
        }
    }

    #[test]
    fn each_segment_follows_the_mode_of_its_first_key() {
        let track = Track {
            keys: vec![
                key(0.0, 0.0, Interpolation::Linear),
                key(10.0, 10.0, Interpolation::Hold),
                key(20.0, 30.0, Interpolation::Curve),
                key(30.0, 40.0, Interpolation::Hold),
            ],
        };
        assert_eq!(track.sample(-5.0), Some(0.0));
        assert_eq!(track.sample(5.0), Some(5.0));
        assert_eq!(track.sample(15.0), Some(10.0));
        assert_eq!(track.sample(25.0), Some(35.0));
        assert_eq!(track.sample(99.0), Some(40.0));
        assert_eq!(Track::default().sample(1.0), None);
    }

    #[test]
    fn a_curve_leaves_and_arrives_with_its_slopes() {
        let mut start = key(0.0, 0.0, Interpolation::Curve);
        let mut end = key(10.0, 10.0, Interpolation::Curve);
        (start.leaving, end.arriving) = (1.0, 1.0);
        let track = Track {
            keys: vec![start, end],
        };
        assert!((track.sample(3.0).expect("a value") - 3.0).abs() < 1e-5);
    }
}
