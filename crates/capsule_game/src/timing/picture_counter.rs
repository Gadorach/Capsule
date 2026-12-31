use std::time::{Duration, Instant};

/// Time over which the pictures are counted.
const PERIOD: Duration = Duration::from_millis(500);

/// Counts the pictures of a second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PictureCounter {
    /// When the count began.
    since: Option<Instant>,
    pictures: u32,
    /// The pictures of a second, by the last count.
    rate: Option<u32>,
}

impl PictureCounter {
    /// Counts a picture that is shown at a moment.
    pub fn record(&mut self, now: Instant) {
        let Some(since) = self.since else {
            self.since = Some(now);
            return;
        };
        self.pictures += 1;
        let time = now.saturating_duration_since(since);
        if time >= PERIOD {
            let rate = f64::from(self.pictures) / time.as_secs_f64();
            *self = Self {
                since: Some(now),
                pictures: 0,
                rate: Some(rate.round() as u32),
            };
        }
    }

    /// The pictures of a second, once they are known.
    pub const fn rate(&self) -> Option<u32> {
        self.rate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pictures_of_a_second_are_known_after_a_while() {
        let start = Instant::now();
        let mut counter = PictureCounter::default();
        for picture in 0..=30 {
            assert_eq!(counter.rate(), None);
            counter.record(start + Duration::from_micros(16_667) * picture);
        }
        assert_eq!(counter.rate(), Some(60));
        for picture in 1..=60 {
            counter.record(start + Duration::from_micros(500_010) + Duration::from_micros(8_334) * picture);
        }
        assert_eq!(counter.rate(), Some(120));
    }
}
