use std::time::{Duration, Instant};

use super::{PictureMeter, PictureTimes};

/// Time between two lines of the log.
const PERIOD: Duration = Duration::from_secs(10);

/// The moments of one picture of a window.
#[derive(Debug, Clone, Copy)]
pub struct PictureMoments {
    /// When the display asked for it.
    pub begun: Instant,
    /// The moment the picture stands for.
    pub shown: Instant,
    /// When the ticks of the game were over.
    pub played: Instant,
    /// When it was given to the display.
    pub ready: Instant,
}

/// Writes in the log how long the pictures of a window take, again and again.
#[derive(Debug, Clone, Default)]
pub struct LiveMeter {
    meter: PictureMeter,
    last: Option<PictureMoments>,
}

impl LiveMeter {
    /// Remembers one picture, `interval` being the time between two pictures of the display if it is known.
    pub fn record(&mut self, moments: PictureMoments, interval: Option<Duration>) {
        let Some(last) = self.last.replace(moments) else {
            return;
        };
        let since_last = moments.begun - last.begun;
        let times = PictureTimes {
            interval: since_last,
            uneven: since_last.abs_diff(moments.shown - last.shown),
            whole: moments.ready - moments.begun,
            ticks: moments.played - moments.begun,
            drawing: moments.ready - moments.played,
        };
        self.meter.record(times, interval);
        if self.meter.elapsed() >= PERIOD {
            self.meter.report();
        }
    }

    /// Does not count the time until the next picture, the window being hidden.
    pub const fn pause(&mut self) {
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTERVAL: Duration = Duration::from_millis(16);

    fn picture(start: Instant, begun: Duration) -> PictureMoments {
        let begun = start + begun;
        PictureMoments {
            begun,
            shown: begun,
            played: begun + INTERVAL / 4,
            ready: begun + INTERVAL / 2,
        }
    }

    #[test]
    fn the_time_between_pictures_adds_up_to_a_report() {
        let start = Instant::now();
        let mut live = LiveMeter::default();
        live.record(picture(start, Duration::ZERO), Some(INTERVAL));
        assert_eq!(live.meter.elapsed(), Duration::ZERO);
        live.record(picture(start, INTERVAL), Some(INTERVAL));
        assert_eq!(live.meter.elapsed(), INTERVAL);
        live.record(picture(start, INTERVAL + PERIOD), Some(INTERVAL));
        assert_eq!(live.meter.elapsed(), Duration::ZERO);
    }

    #[test]
    fn a_hidden_window_does_not_count() {
        let start = Instant::now();
        let mut live = LiveMeter::default();
        live.record(picture(start, Duration::ZERO), Some(INTERVAL));
        live.pause();
        live.record(picture(start, PERIOD), Some(INTERVAL));
        assert_eq!(live.meter.elapsed(), Duration::ZERO);
    }
}
