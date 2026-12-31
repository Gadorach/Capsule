use glam::{Quat, Vec3};

/// Largest distance between a value that is left out and what the others give at its moment.
const TOLERANCE: f32 = 1e-4;

/// A value that has keys, which programs go straight between.
pub(super) trait KeyValue: Copy {
    /// What there is at a share of the way to another value.
    fn on_the_way(self, other: Self, share: f32) -> Self;

    /// Whether another value cannot be told from this one.
    fn is_same(self, other: Self) -> bool;
}

impl KeyValue for Vec3 {
    fn on_the_way(self, other: Self, share: f32) -> Self {
        self.lerp(other, share)
    }

    fn is_same(self, other: Self) -> bool {
        self.abs_diff_eq(other, TOLERANCE)
    }
}

impl KeyValue for Quat {
    fn on_the_way(self, other: Self, share: f32) -> Self {
        self.slerp(other, share)
    }

    fn is_same(self, other: Self) -> bool {
        // A turn is written two ways.
        self.abs_diff_eq(other, TOLERANCE) || self.abs_diff_eq(-other, TOLERANCE)
    }
}

/// The positions of the keys to keep among those of every frame, so that straight ways between them give the others.
pub(super) fn needed_keys<T: KeyValue>(values: &[T]) -> Vec<usize> {
    let mut kept = Vec::new();
    let mut start = 0;
    while start < values.len() {
        kept.push(start);
        let mut end = start + 1;
        while end + 1 < values.len() && is_straight(values, start, end + 1) {
            end += 1;
        }
        if end >= values.len() {
            break;
        }
        start = end;
    }
    if let [first, last] = kept[..]
        && values[first].is_same(values[last])
    {
        // A value that never changes needs a single key.
        kept.truncate(1);
    }
    kept
}

fn is_straight<T: KeyValue>(values: &[T], start: usize, end: usize) -> bool {
    let length = (end - start) as f32;
    (start + 1..end).all(|position| {
        let share = (position - start) as f32 / length;
        let there = values[start].on_the_way(values[end], share);
        there.is_same(values[position])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(values: &[f32]) -> Vec<usize> {
        needed_keys(&values.iter().copied().map(Vec3::splat).collect::<Vec<_>>())
    }

    #[test]
    fn only_the_corners_of_a_curve_are_kept() {
        assert_eq!(kept(&[0.0, 1.0, 2.0, 3.0, 2.0, 1.0]), [0, 3, 5]);
        assert_eq!(kept(&[4.0; 9]), [0]);
        assert_eq!(kept(&[0.0, 0.0, 5.0, 5.0]), [0, 1, 2, 3]);
        assert_eq!(kept(&[1.0]), [0]);
        assert!(kept(&[]).is_empty());
    }

    #[test]
    fn a_turn_that_goes_on_has_two_keys() {
        let turn = |angle: f32| Quat::from_rotation_y(angle);
        let steady = [0.0, 0.5, 1.0, 1.5].map(turn);
        assert_eq!(needed_keys(&steady), [0, 3]);
        let faster = [0.0, 0.5, 1.5].map(turn);
        assert_eq!(needed_keys(&faster), [0, 1, 2]);
        assert_eq!(needed_keys(&[turn(1.0); 5]), [0]);
    }
}
