use std::collections::BTreeMap;

use capsule_content::definition::borg::part::{PartDefinition, StreamingPart};
use glam::{Affine3A, Mat3A, Vec3, Vec3A};

use crate::unit::{UnitPose, UnitProfile};

/// Slot of the root joint of a body.
const ROOT: usize = 0;

/// The parts of a unit that stream behind its body.
#[derive(Debug, Clone, Default)]
pub(super) struct StreamingParts {
    /// How each of them streams, by name.
    streams: BTreeMap<String, Stream>,
    /// Where the unit was a tick before.
    position: Vec3,
}

/// How a part streams.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stream {
    /// Where its end is.
    end: Vec3A,
    /// The wind, along the axes of the root joint.
    wind: Vec3A,
}

impl StreamingParts {
    /// Lets a tick pass, and puts them at their places in the pose of a unit that is somewhere.
    pub(super) fn follow(&mut self, pose: &mut UnitPose, profile: &UnitProfile, position: Vec3) {
        let movement = Vec3A::from(position - self.position);
        self.position = position;
        let parts = profile.borg.parts.iter();
        let streaming = parts.filter_map(|(name, part)| Some((name, part, part.streams.as_ref()?)));
        for (name, part, streams) in streaming {
            let holder = Holder::new(pose, part);
            let stream = self.streams.entry(name.clone());
            let stream = stream.or_insert_with(|| Stream {
                end: holder.joint.transform_point3a(streams.first_end.into()),
                wind: streams.wind.into(),
            });
            *stream = holder.next(streams, *stream, movement);
            let axes = holder.axes(stream.end);
            pose.place_follower(&profile.skeleton, name, axes);
        }
    }

    /// Leaves them where the next pose puts them.
    pub(super) fn reset(&mut self) {
        self.streams.clear();
    }

    /// Moves them with the unit when something pushes it.
    pub(super) fn shift(&mut self, movement: Vec3) {
        self.position += movement;
        for stream in self.streams.values_mut() {
            stream.end += Vec3A::from(movement);
        }
    }
}

/// What holds a part that streams.
#[derive(Debug, Clone, Copy)]
struct Holder {
    joint: Affine3A,
    root: Affine3A,
    /// Place the part streams from.
    start: Vec3A,
}

impl Holder {
    fn new(pose: &UnitPose, part: &PartDefinition) -> Self {
        let joint = pose.joint(Some(part.joint));
        Self {
            joint,
            root: pose.joint(Some(ROOT)),
            start: joint.transform_point3a(part.translation.into()),
        }
    }

    /// The part a tick later, `movement` being the one of the unit.
    fn next(&self, streams: &StreamingPart, stream: Stream, movement: Vec3A) -> Stream {
        let front = self.root.matrix3.z_axis.normalize_or(Vec3A::Z);
        let wanted = if movement.dot(front) < 0.0 {
            streams.backing_wind
        } else if movement.y > 0.0 {
            streams.rising_wind
        } else {
            streams.wind
        };
        let step = Vec3A::splat(streams.wind_step);
        let wind = stream.wind + (Vec3A::from(wanted) - stream.wind).clamp(-step, step);
        let blown = stream.end + self.root.matrix3 * wind;
        let limit = self.root.transform_point3a(streams.limit.into());
        let end = blown - front * (blown - limit).dot(front).max(0.0);
        let way = (self.start - end).normalize_or(front);
        Stream {
            end: self.start - way * streams.length,
            wind,
        }
    }

    /// The axes of the part, the third one of which points away from its end.
    fn axes(&self, end: Vec3A) -> Affine3A {
        let Mat3A {
            x_axis,
            y_axis,
            z_axis,
        } = self.root.matrix3;
        let ahead = (self.start - end).normalize_or(Vec3A::Z);
        let up = ahead.cross(x_axis).normalize_or(Vec3A::Y);
        let matrix3 = Mat3A::from_cols(
            up.cross(ahead) * x_axis.length(),
            up * y_axis.length(),
            ahead * z_axis.length(),
        );
        Affine3A {
            matrix3,
            translation: self.start,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCARF: StreamingPart = StreamingPart {
        length: 40.0,
        first_end: [0.0, 10.0, -40.0],
        limit: [0.0, 0.0, -10.0],
        wind: [0.0, 0.0, -20.0],
        rising_wind: [0.0, -20.0, 0.0],
        backing_wind: [0.0, 0.0, -60.0],
        wind_step: 4.0,
    };

    fn holder() -> Holder {
        Holder {
            joint: Affine3A::IDENTITY,
            root: Affine3A::from_scale(Vec3::splat(2.0)),
            start: Vec3A::Y * 10.0,
        }
    }

    fn after(ticks: usize, movement: Vec3A) -> Stream {
        let first = Stream {
            end: SCARF.first_end.into(),
            wind: SCARF.wind.into(),
        };
        (0..ticks).fold(first, |stream, _| holder().next(&SCARF, stream, movement))
    }

    #[test]
    fn a_scarf_streams_straight_behind_and_keeps_its_length() {
        let stream = after(20, Vec3A::Z);
        assert!(
            stream.end.abs_diff_eq(Vec3A::new(0.0, 10.0, -40.0), 1e-3),
            "{stream:?}"
        );
        let axes = holder().axes(stream.end);
        assert!(
            axes.matrix3
                .abs_diff_eq(Mat3A::from_diagonal(Vec3::splat(2.0)), 1e-4)
        );
    }

    #[test]
    fn a_scarf_hangs_when_its_unit_rises_but_stays_behind_it() {
        let stream = after(60, Vec3A::Y);
        assert!(stream.end.y < -20.0, "{stream:?}");
        assert!(stream.end.z < -5.0, "{stream:?}");
    }

    #[test]
    fn the_wind_changes_little_by_little() {
        let winds: Vec<_> = (0..4).map(|ticks| after(ticks, Vec3A::NEG_Z).wind.z).collect();
        assert_eq!(winds, [-20.0, -24.0, -28.0, -32.0]);
    }
}
