use std::time::{Duration, Instant};

/// Share of the distance to the real time that each picture goes through.
const CORRECTION: f32 = 0.1;

/// Tells the moment each picture stands for, without the small delays the system adds to the regular pictures of the
/// display.
#[derive(Debug, Clone, Copy)]
pub struct PictureClock {
    /// Time between two pictures of the display, or nothing when the game does not wait for it.
    interval: Option<Duration>,
    moment: Instant,
}

impl PictureClock {
    /// Starts at a moment.
    pub const fn new(interval: Option<Duration>, now: Instant) -> Self {
        Self {
            interval,
            moment: now,
        }
    }

    /// Changes the time between two pictures of the display.
    pub const fn set_interval(&mut self, interval: Option<Duration>) {
        self.interval = interval;
    }

    /// The moment the next picture stands for, the display having just asked for it.
    ///
    /// The moments never go back.
    pub fn next(&mut self, now: Instant) -> Instant {
        let Some(interval) = self.interval.filter(|interval| !interval.is_zero()) else {
            self.moment = now.max(self.moment);
            return self.moment;
        };
        let waited = now.saturating_duration_since(self.moment);
        let pictures = waited.div_duration_f32(interval).round().max(1.0);
        let planned = self.moment + interval.mul_f32(pictures);
        let early = planned.saturating_duration_since(now);
        let late = now.saturating_duration_since(planned);
        self.moment = if early > interval {
            now.max(self.moment)
        } else {
            planned + late.mul_f32(CORRECTION) - early.mul_f32(CORRECTION)
        };
        self.moment
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTERVAL: Duration = Duration::from_millis(10);

    /// Time between the moments of pictures asked for at these times, in microseconds.
    fn steps(interval: Option<Duration>, times: &[u64]) -> Vec<Duration> {
        let start = Instant::now();
        let mut clock = PictureClock::new(interval, start);
        let mut last = start;
        let steps = times.iter().map(|time| {
            let moment = clock.next(start + Duration::from_micros(*time));
            moment.duration_since(std::mem::replace(&mut last, moment))
        });
        steps.collect()
    }

    #[test]
    fn small_delays_disappear() {
        let steps = steps(Some(INTERVAL), &[10_900, 19_800, 32_000, 40_000, 50_500]);
        assert!(
            steps.iter().all(|step| step.abs_diff(INTERVAL) < INTERVAL / 20),
            "{steps:?}"
        );
    }

    #[test]
    fn missed_pictures_count() {
        let steps = steps(Some(INTERVAL), &[10_000, 40_000, 50_000]);
        assert_eq!(steps, [INTERVAL, INTERVAL * 3, INTERVAL]);
    }

    #[test]
    fn a_display_that_does_not_wait_gives_the_real_time() {
        let microseconds = Duration::from_micros;
        assert_eq!(
            steps(None, &[1200, 2000]),
            [microseconds(1200), microseconds(800)]
        );
    }

    #[test]
    fn the_time_never_runs_ahead_for_long() {
        let times: Vec<u64> = (1..=500).map(|picture| picture * 2000).collect();
        let total: Duration = steps(Some(INTERVAL), &times).iter().sum();
        assert!(total <= Duration::from_secs(1) + INTERVAL * 2, "{total:?}");
    }
}
