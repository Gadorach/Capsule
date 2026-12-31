use std::time::Duration;

use tracing::{debug, info};

use super::PictureTimes;
use super::time_summary::TimeSummary;

/// Share of the usual interval past which a picture is late.
const LATE_SHARE: f32 = 1.5;

/// Remembers how long the pictures took.
#[derive(Debug, Clone, Default)]
pub struct PictureMeter {
    pictures: Vec<PictureTimes>,
    /// Number of pictures shown more than half an interval too late.
    late: usize,
}

impl PictureMeter {
    /// Remembers one picture, `interval` being the time between two pictures of the display if it is known.
    pub fn record(&mut self, times: PictureTimes, interval: Option<Duration>) {
        self.pictures.push(times);
        if interval.is_some_and(|interval| times.interval > interval.mul_f32(LATE_SHARE)) {
            self.late += 1;
            debug!(second = self.elapsed().as_secs_f32(), ?times, "late picture");
        }
    }

    /// Time covered by the pictures.
    pub fn elapsed(&self) -> Duration {
        self.pictures.iter().map(|times| times.interval).sum()
    }

    /// Writes the times in the log, the usual one, that of the slowest hundredth and the worst one, then forgets
    /// the pictures.
    pub fn report(&mut self) {
        let summary = |read: fn(&PictureTimes) -> Duration| {
            TimeSummary::new(self.pictures.iter().map(read)).to_string()
        };
        info!(
            pictures = self.pictures.len(),
            seconds = self.elapsed().as_secs_f32(),
            late = self.late,
            interval = summary(|times| times.interval),
            uneven = summary(|times| times.uneven),
            whole = summary(|times| times.whole),
            ticks = summary(|times| times.ticks),
            drawing = summary(|times| times.drawing),
            "picture times"
        );
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_pictures_are_counted() {
        let mut meter = PictureMeter::default();
        for milliseconds in [16, 17, 33, 16, 50] {
            let times = PictureTimes {
                interval: Duration::from_millis(milliseconds),
                ..PictureTimes::default()
            };
            meter.record(times, Some(Duration::from_millis(16)));
        }
        assert_eq!(meter.late, 2);
        assert_eq!(meter.elapsed(), Duration::from_millis(132));
        meter.report();
        assert_eq!(meter.late, 0);
        assert_eq!(meter.elapsed(), Duration::ZERO);
    }

    #[test]
    fn nothing_is_late_on_an_unknown_display() {
        let mut meter = PictureMeter::default();
        let times = PictureTimes {
            interval: Duration::from_secs(1),
            ..PictureTimes::default()
        };
        meter.record(times, None);
        assert_eq!(meter.late, 0);
    }
}
