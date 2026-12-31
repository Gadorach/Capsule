/// Shares the frames of the sound out between the ticks of the game.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct SoundClock {
    /// What the last tick has left, in frames for a second of ticks.
    rest: u32,
    /// Ticks that have passed.
    ticks: u64,
}

impl SoundClock {
    /// Number of frames of the next tick.
    pub(super) const fn advance(&mut self, rate: u32, tick_rate: u32) -> usize {
        let frames = self.rest + rate;
        self.rest = frames % tick_rate;
        self.ticks += 1;
        (frames / tick_rate) as usize
    }

    /// Number of ticks that have passed.
    pub(super) const fn ticks(&self) -> u64 {
        self.ticks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ticks_of_a_second_have_all_its_frames() {
        let mut clock = SoundClock::default();
        let frames: Vec<_> = (0..60).map(|_| clock.advance(44_099, 60)).collect();
        assert_eq!(frames.iter().sum::<usize>(), 44_099);
        assert!(frames.iter().all(|count| (734..=735).contains(count)));
        assert_eq!(clock.ticks(), 60);
    }
}
