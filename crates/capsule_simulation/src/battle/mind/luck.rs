use fastrand::Rng;
use rhai::{Engine, INT};

/// What a mind draws its numbers from.
#[derive(Debug, Clone)]
pub(crate) struct Luck(Rng);

impl Luck {
    /// The luck of a unit, the same seed always giving the same numbers.
    pub(super) fn new(seed: u64) -> Self {
        Self(Rng::with_seed(seed))
    }

    /// A number from 0, under `count`.
    fn draw(&mut self, count: INT) -> INT {
        self.0.i64(0..count.max(1))
    }

    /// Lets the scripts draw numbers.
    pub(super) fn register(engine: &mut Engine) {
        engine
            .register_type_with_name::<Self>("Luck")
            .register_fn("draw", Self::draw);
    }
}
