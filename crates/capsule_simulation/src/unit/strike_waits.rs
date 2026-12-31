/// Ticks each volume of a swing waits for before the swing strikes anew.
///
/// The time of a volume runs from the moment it appears, whether the swing hits something or not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct StrikeWaits(Vec<Option<u32>>);

impl StrikeWaits {
    /// Lets one tick pass and tells whether the swing strikes anew, `are_there` telling which volumes strike and `repeats` the ticks after which each does it again.
    ///
    /// The first volume to appear in a tick makes the swing strike anew at once, and those that appear with it do in the next tick.
    pub(super) fn pass(
        &mut self,
        are_there: impl ExactSizeIterator<Item = bool>,
        repeats: impl Iterator<Item = Option<u32>>,
    ) -> bool {
        self.0.resize(are_there.len(), None);
        let mut has_appeared = false;
        let mut strikes_anew = false;
        for ((wait, is_there), repeat) in self.0.iter_mut().zip(are_there).zip(repeats) {
            if !is_there {
                *wait = None;
                continue;
            }
            let Some(left) = wait else {
                *wait = Some(if has_appeared {
                    0
                } else {
                    repeat.unwrap_or_default()
                });
                strikes_anew |= !has_appeared;
                has_appeared = true;
                continue;
            };
            *left = left.saturating_sub(1);
            if let Some(repeat) = repeat
                && *left == 0
            {
                *left = repeat;
                strikes_anew = true;
            }
        }
        strikes_anew
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ticks a swing strikes anew in, each of its volumes being told by its first tick, its last one and what it repeats after.
    fn renewals<const COUNT: usize>(volumes: [(u32, u32, Option<u32>); COUNT]) -> Vec<u32> {
        let mut waits = StrikeWaits::default();
        let is_renewed = |tick: &u32| {
            waits.pass(
                volumes
                    .iter()
                    .map(|(first, last, _)| (first..=last).contains(&tick)),
                volumes.iter().map(|(_, _, repeat)| *repeat),
            )
        };
        (0..12).filter(is_renewed).collect()
    }

    #[test]
    fn a_swing_strikes_anew_as_a_volume_appears_then_each_time_it_repeats() {
        assert_eq!(renewals([(1, 11, None)]), [1]);
        assert_eq!(renewals([(1, 11, Some(4))]), [1, 5, 9]);
        assert_eq!(renewals([(1, 3, None), (6, 9, None)]), [1, 6]);
    }

    #[test]
    fn volumes_that_appear_together_repeat_a_tick_apart() {
        assert_eq!(renewals([(1, 11, Some(5)), (1, 11, Some(5))]), [1, 2, 6, 7, 11]);
        assert_eq!(renewals([(1, 11, None), (1, 11, None)]), [1]);
    }
}
