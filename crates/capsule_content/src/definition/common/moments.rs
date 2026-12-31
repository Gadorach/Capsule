/// The numbers at a tick between those of some moments, each one starting with its tick.
///
/// The first and the last ones go on before and after it.
#[must_use]
pub fn numbers_at<const SIZE: usize>(moments: &[[f32; SIZE]], tick: f32) -> Option<[f32; SIZE]> {
    let next = moments.partition_point(|moment| moment.first().is_some_and(|start| *start <= tick));
    let from = moments.get(next.saturating_sub(1))?;
    let to = moments.get(next).unwrap_or(from);
    let length = to.first()? - from.first()?;
    let share = if length > 0.0 {
        ((tick - from.first()?) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut numbers = *from;
    for (number, last) in numbers.iter_mut().zip(to) {
        *number += (last - *number) * share;
    }
    Some(numbers)
}

/// Some moments as they are when the ones before a tick have already gone.
#[must_use]
pub fn moments_from<const SIZE: usize>(moments: &[[f32; SIZE]], tick: f32) -> Vec<[f32; SIZE]> {
    let is_later = |moment: &&[f32; SIZE]| moment.first().is_some_and(|start| *start > tick);
    let later = moments.iter().filter(is_later).copied();
    let mut left: Vec<_> = numbers_at(moments, tick).into_iter().chain(later).collect();
    for start in left.iter_mut().filter_map(|moment| moment.first_mut()) {
        *start = (*start - tick).max(0.0);
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_go_from_a_moment_to_the_next_one() {
        let moments = [[2.0, 1.0, 4.0], [6.0, 3.0, 0.0]];
        let at = |tick| numbers_at(&moments, tick).map(|[_, first, second]| [first, second]);
        assert_eq!(at(0.0), Some([1.0, 4.0]));
        assert_eq!(at(3.0), Some([1.5, 3.0]));
        assert_eq!(at(9.0), Some([3.0, 0.0]));
        assert_eq!(numbers_at::<2>(&[], 1.0), None);
    }

    #[test]
    fn two_moments_at_the_same_tick_change_the_numbers_at_once() {
        let moments = [[0.0, 1.0], [5.0, 1.0], [5.0, 3.0]];
        assert_eq!(numbers_at(&moments, 4.0), Some([4.0, 1.0]));
        assert_eq!(numbers_at(&moments, 5.0), Some([5.0, 3.0]));
    }

    #[test]
    fn the_moments_that_have_gone_leave_what_they_have_come_to() {
        let moments = [[0.0, 1.0], [4.0, 3.0], [6.0, 0.0]];
        assert_eq!(moments_from(&moments, 0.0), moments);
        assert_eq!(moments_from(&moments, 1.0), [[0.0, 1.5], [3.0, 3.0], [5.0, 0.0]]);
        assert_eq!(moments_from(&moments, 8.0), [[0.0, 0.0]]);
        assert!(moments_from::<2>(&[], 1.0).is_empty());
    }
}
