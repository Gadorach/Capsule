use crate::board::Shared;

/// How long the screens have run since the game has started, every copy being the same clock.
#[derive(Debug, Clone, Default)]
pub struct ScreenClock(Shared<u32>);

impl From<u32> for ScreenClock {
    fn from(ticks: u32) -> Self {
        Self(Shared::new(ticks))
    }
}

impl ScreenClock {
    /// Ticks all the screens have run.
    #[must_use]
    pub fn ticks(&self) -> u32 {
        *self.0.lock()
    }

    pub(super) fn advance(&self) {
        let mut ticks = self.0.lock();
        *ticks = ticks.wrapping_add(1);
    }
}
