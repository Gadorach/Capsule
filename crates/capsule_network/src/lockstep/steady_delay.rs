use std::time::Duration;

use tracing::debug;

use super::InputDelay;

/// Ticks between two looks at how the game goes.
const WATCHED_TICKS: u32 = 120;
/// Longest time lost between two looks that nobody feels.
const UNFELT_TIME: Duration = Duration::from_millis(50);
/// Longest wait that inputs which are given earlier can spare, a longer one having another reason, such as a screen that loads.
const LONGEST_WAIT: Duration = Duration::from_millis(250);
/// Looks that find nothing late before the delay gets shorter.
const CALM_LOOKS: u32 = 15;
/// Looks before the delay can get longer again when that has been useless.
const REST_LOOKS: u32 = 5;
/// Ticks that everything the others do has to be early by for the delay to get shorter.
const SPARE_TICKS: u32 = 2;
/// Ticks by which the delay gets longer before what this changes is judged.
const TRIAL_TICKS: u32 = 2;
/// Most ticks added to the first delay, for the player not to pay for a computer that is slow from time to time.
const ADDED_TICKS: u32 = 5;
/// Share of the time lost under which the rest has to be for a longer delay to be useful.
const USEFUL_SHARE: (u32, u32) = (2, 3);

/// The delay of a computer, which gets longer when the game often waits for the others and shorter once there is time to spare.
///
/// Each computer has its own delay.
/// Whoever waits becomes later than the others, so that what one computer gives earlier is time for all of them.
#[derive(Debug, Clone)]
pub(super) struct SteadyDelay {
    delay: InputDelay,
    longest: InputDelay,
    /// Ticks since the last look, the time that has been lost, and the ticks that the others are early by at least.
    ticks: u32,
    lost: Duration,
    spare: u32,
    /// The time lost before the delay got longer and the ticks by which it did, until this is judged.
    trial: Option<(Duration, u32)>,
    /// Looks that have found nothing late.
    calm: u32,
    /// Looks that are left before the delay can get longer.
    rest: u32,
}

impl SteadyDelay {
    /// Starts with a delay.
    pub(super) fn new(delay: InputDelay) -> Self {
        Self {
            delay,
            longest: delay.longer(ADDED_TICKS),
            ticks: 0,
            lost: Duration::ZERO,
            spare: u32::MAX,
            trial: None,
            calm: 0,
            rest: 0,
        }
    }

    /// The number of ticks.
    pub(super) const fn ticks(&self) -> u32 {
        self.delay.ticks()
    }

    /// The game has waited for somebody.
    pub(super) fn wait(&mut self, time: Duration) {
        if time <= LONGEST_WAIT {
            self.lost += time;
        } else {
            self.start_again();
        }
    }

    /// Forgets what has happened since the last look.
    const fn start_again(&mut self) {
        (self.ticks, self.lost, self.spare) = (0, Duration::ZERO, u32::MAX);
    }

    /// The game goes to the next tick, what the others do being known for some more.
    pub(super) fn advance(&mut self, spare: u32) {
        self.spare = self.spare.min(spare);
        self.ticks += 1;
        if self.ticks < WATCHED_TICKS {
            return;
        }
        let before = self.delay;
        self.look();
        if self.delay != before {
            debug!(
                delay = self.delay.ticks(),
                lost = ?self.lost,
                "the delay changes"
            );
        }
        self.start_again();
    }

    fn look(&mut self) {
        let trial = self.trial.take();
        if self.rest > 0 {
            self.rest -= 1;
        } else if self.lost <= UNFELT_TIME {
            self.calm = if self.spare < SPARE_TICKS {
                0
            } else {
                self.calm + 1
            };
            if self.calm == CALM_LOOKS {
                self.calm = 0;
                self.delay = self.delay.shorter(1);
            }
        } else {
            self.calm = 0;
            let (lost, ticks) = trial.unwrap_or((self.lost, 0));
            let (most, whole) = USEFUL_SHARE;
            if ticks < TRIAL_TICKS {
                self.lengthen(lost, ticks);
            } else if self.lost * whole < lost * most {
                self.lengthen(self.lost, 0);
            } else {
                // A computer that is too slow makes the others wait whatever the delay is.
                self.delay = self.delay.shorter(ticks);
                self.rest = REST_LOOKS;
            }
        }
    }

    /// Makes the delay one tick longer than after some others, before which some time was lost.
    fn lengthen(&mut self, lost: Duration, ticks: u32) {
        if self.delay < self.longest {
            self.delay = self.delay.longer(1);
            self.trial = Some((lost, ticks + 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delay() -> SteadyDelay {
        let delay = SteadyDelay::new(InputDelay::new(Duration::from_millis(40), 60));
        assert_eq!(delay.ticks(), 5);
        delay
    }

    /// Goes on for some looks, each of which finds some waits of 10 ms.
    fn go_on(delay: &mut SteadyDelay, looks: u32, waits: u32, spare: u32) {
        for _ in 0..looks {
            (0..waits).for_each(|_| delay.wait(Duration::from_millis(10)));
            (0..WATCHED_TICKS).for_each(|_| delay.advance(spare));
        }
    }

    #[test]
    fn a_game_that_often_waits_has_a_longer_delay() {
        let mut delay = delay();
        go_on(&mut delay, TRIAL_TICKS, 30, 0);
        assert_eq!(delay.ticks(), 7);
        go_on(&mut delay, 1, 10, 0);
        assert_eq!(delay.ticks(), 8);
        go_on(&mut delay, CALM_LOOKS * 4, 5, 1);
        assert_eq!(delay.ticks(), 8);
        for _ in 0..ADDED_TICKS {
            go_on(&mut delay, 1, 10, 0);
            go_on(&mut delay, 1, 0, 0);
        }
        assert_eq!(delay.ticks(), 10);
    }

    #[test]
    fn a_long_wait_has_another_reason_than_the_network() {
        let mut delay = delay();
        // What has been lost before is not known to come from the network either.
        delay.wait(LONGEST_WAIT);
        delay.wait(Duration::from_secs(3));
        go_on(&mut delay, 1, 0, 0);
        assert_eq!(delay.ticks(), 5);
    }

    #[test]
    fn a_game_with_time_to_spare_has_a_shorter_delay() {
        let mut delay = delay();
        go_on(&mut delay, CALM_LOOKS - 1, 0, 3);
        assert_eq!(delay.ticks(), 5);
        go_on(&mut delay, 1, 0, 3);
        assert_eq!(delay.ticks(), 4);
        go_on(&mut delay, CALM_LOOKS * 20, 0, u32::MAX);
        assert_eq!(delay.ticks(), 2);
    }

    #[test]
    fn a_slow_computer_does_not_make_the_delay_of_the_others_longer() {
        let mut delay = delay();
        go_on(&mut delay, TRIAL_TICKS, 40, 0);
        assert_eq!(delay.ticks(), 7);
        for _ in 0..=REST_LOOKS {
            go_on(&mut delay, 1, 40, 0);
            assert_eq!(delay.ticks(), 5);
        }
    }
}
