use capsule_disc::bytes::OutOfBounds;
use glam::Vec3;

use crate::hsd::Archive;

const SPLINE_KIND: usize = 0x00;
const SPLINE_POINT_COUNT: usize = 0x02;
const SPLINE_TENSION: usize = 0x04;
const SPLINE_POINTS: usize = 0x08;
const SPLINE_LENGTH: usize = 0x0c;
const SPLINE_SHARES: usize = 0x10;
const SPLINE_SPEEDS: usize = 0x14;

const KIND_LINEAR: u8 = 0;
const KIND_BEZIER: u8 = 1;
const KIND_B_SPLINE: u8 = 2;

const VECTOR_SIZE: usize = 12;
const FLOAT_SIZE: usize = 4;
/// Coefficients of the square of the speed along a segment, the highest power first.
const SPEED_COEFFICIENTS: usize = 5;
/// Points of a segment of a curve.
const SEGMENT_POINTS: usize = 4;
/// Points between the starts of two segments of a Bézier curve.
const BEZIER_STEP: usize = 3;

/// Steps used to measure the length of a piece of a segment, which must be even.
const MEASURE_STEPS: u8 = 8;
/// Error allowed when looking for a place on a segment.
const SEARCH_PRECISION: f32 = 0.00001;

/// How the points of a spline shape it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SplineKind {
    /// Straight lines from point to point.
    Linear,
    /// Curves through every third point, pulled by the others.
    Bezier,
    /// A smooth curve near its points.
    BSpline,
    /// A curve through its points, except the first and the last.
    Cardinal {
        /// How much the curve bends at its points.
        tension: f32,
    },
}

/// A curve in space, which can be followed at a constant speed.
#[derive(Debug, Clone, PartialEq)]
pub struct Spline {
    /// How the points shape the curve.
    pub kind: SplineKind,
    /// The points.
    pub points: Vec<Vec3>,
    /// Length of the whole curve.
    pub length: f32,
    /// Share of the length reached at the start of each segment, then at the end of the last one.
    pub shares: Vec<f32>,
    /// For each segment, the coefficients of the square of the speed, the highest power first.
    pub speeds: Vec<[f32; SPEED_COEFFICIENTS]>,
}

impl Spline {
    /// Reads the spline stored at `offset`.
    pub(super) fn read(archive: &Archive, offset: usize) -> Result<Self, OutOfBounds> {
        let data = archive.data();
        let count = usize::from(data.u16(offset + SPLINE_POINT_COUNT)?);
        let segments = count.saturating_sub(1);
        let (kind, point_count) = match data.u8(offset + SPLINE_KIND)? {
            KIND_LINEAR => (SplineKind::Linear, count),
            KIND_BEZIER => (SplineKind::Bezier, segments * BEZIER_STEP + 1),
            KIND_B_SPLINE => (SplineKind::BSpline, segments + BEZIER_STEP),
            _ => {
                let tension = data.f32(offset + SPLINE_TENSION)?;
                (SplineKind::Cardinal { tension }, segments + BEZIER_STEP)
            }
        };
        let list = |field: usize, length: usize| {
            let start = archive.pointer(offset + field);
            (0..start.map_or(0, |_| length)).map(move |index| start.unwrap_or_default() + index * FLOAT_SIZE)
        };
        let points = archive
            .pointer(offset + SPLINE_POINTS)
            .map(|start| (0..point_count).map(move |index| start + index * VECTOR_SIZE))
            .into_iter()
            .flatten()
            .map(|point| data.vector3(point).map(Vec3::from_array))
            .collect::<Result<_, _>>()?;
        let shares = list(SPLINE_SHARES, count)
            .map(|share| data.f32(share))
            .collect::<Result<_, _>>()?;
        let coefficients = list(SPLINE_SPEEDS, segments * SPEED_COEFFICIENTS)
            .map(|coefficient| data.f32(coefficient))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            kind,
            points,
            length: data.f32(offset + SPLINE_LENGTH)?,
            shares,
            speeds: coefficients.as_chunks().0.to_vec(),
        })
    }

    /// The place reached after a share of the length, from 0 to 1.
    #[must_use]
    pub fn place(&self, share: f32) -> Option<Vec3> {
        let last = self.shares.len().checked_sub(2)?;
        let share = share.clamp(0.0, 1.0);
        let segment = self
            .shares
            .iter()
            .skip(1)
            .position(|&end| end >= share)
            .unwrap_or(last)
            .min(last);
        self.segment_place(segment, self.progress(segment, share))
    }

    /// Progress on a segment, from 0 to 1, where a share of the whole length is reached.
    fn progress(&self, segment: usize, share: f32) -> f32 {
        let covered = share - self.shares[segment];
        let Some(speed) = self
            .speeds
            .get(segment)
            .filter(|_| self.kind != SplineKind::Linear)
        else {
            let whole = self.shares[segment + 1] - self.shares[segment];
            return if whole > 0.0 { covered / whole } else { 0.0 };
        };
        let mut remaining = self.length * covered;
        let (mut start, mut end) = (0.0_f32, 1.0_f32);
        while end - start >= SEARCH_PRECISION {
            let middle = f32::midpoint(start, end);
            let length = measured(speed, start, middle);
            if remaining < length + SEARCH_PRECISION {
                end = middle;
            } else {
                start = middle;
                remaining -= length;
            }
        }
        end
    }

    fn segment_place(&self, segment: usize, progress: f32) -> Option<Vec3> {
        let squared = progress * progress;
        let cubed = squared * progress;
        let rest = 1.0 - progress;
        let (first, weights) = match self.kind {
            SplineKind::Linear => {
                let (start, end) = (self.points.get(segment)?, self.points.get(segment + 1)?);
                return Some(start.lerp(*end, progress));
            }
            SplineKind::Bezier => (
                segment * BEZIER_STEP,
                [
                    rest * rest * rest,
                    3.0 * progress * rest * rest,
                    3.0 * squared * rest,
                    cubed,
                ],
            ),
            SplineKind::BSpline => (
                segment,
                [
                    rest * rest * rest,
                    3.0 * cubed - 6.0 * squared + 4.0,
                    3.0 * (progress + squared - cubed) + 1.0,
                    cubed,
                ]
                .map(|weight| weight / 6.0),
            ),
            SplineKind::Cardinal { tension } => (
                segment,
                [
                    tension * (2.0 * squared - cubed - progress),
                    (2.0 - tension) * cubed + (tension - 3.0) * squared + 1.0,
                    (tension - 2.0) * cubed + (3.0 - 2.0 * tension) * squared + tension * progress,
                    tension * (cubed - squared),
                ],
            ),
        };
        let points = self.points.get(first..first + SEGMENT_POINTS)?;
        Some(
            points
                .iter()
                .zip(weights)
                .map(|(&point, weight)| point * weight)
                .sum(),
        )
    }
}

/// Length of a segment between two progresses, by Simpson's rule.
fn measured(speed: &[f32; SPEED_COEFFICIENTS], start: f32, end: f32) -> f32 {
    let step = (end - start) / f32::from(MEASURE_STEPS);
    let speed_at = |progress: f32| {
        let squared = speed
            .iter()
            .fold(0.0, |sum, coefficient| sum * progress + coefficient);
        squared.max(0.0).sqrt()
    };
    let middle: f32 = (1..MEASURE_STEPS)
        .map(|index| {
            let weight = if index.is_multiple_of(2) { 2.0 } else { 4.0 };
            weight * speed_at(start + step * f32::from(index))
        })
        .sum();
    step * (speed_at(start) + middle + speed_at(end)) / 3.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A straight line of length 6 whose first segment is run faster and faster.
    fn accelerating() -> Spline {
        Spline {
            kind: SplineKind::Bezier,
            points: vec![Vec3::ZERO, Vec3::ZERO, Vec3::X * 2.0, Vec3::X * 6.0],
            length: 6.0,
            shares: vec![0.0, 1.0],
            // The place is 6 t², and its speed 12 t.
            speeds: vec![[0.0, 0.0, 144.0, 0.0, 0.0]],
        }
    }

    #[test]
    fn a_curve_is_followed_at_a_constant_speed() {
        let spline = accelerating();
        for share in [0.0, 0.25, 0.5, 1.0] {
            let place = spline.place(share).expect("a place on the curve");
            assert!((place.x - 6.0 * share).abs() < 1e-2, "{share}: {place}");
        }
    }

    #[test]
    fn a_cardinal_curve_goes_through_its_inner_points() {
        let spline = Spline {
            kind: SplineKind::Cardinal { tension: 0.5 },
            points: vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z],
            length: 1.0,
            shares: vec![0.0, 1.0],
            speeds: Vec::new(),
        };
        assert_eq!(spline.place(0.0), Some(Vec3::X));
        assert_eq!(spline.place(1.0), Some(Vec3::Y));
    }

    #[test]
    fn an_empty_curve_has_no_place() {
        let spline = Spline {
            kind: SplineKind::Linear,
            points: Vec::new(),
            length: 0.0,
            shares: Vec::new(),
            speeds: Vec::new(),
        };
        assert_eq!(spline.place(0.5), None);
    }
}
