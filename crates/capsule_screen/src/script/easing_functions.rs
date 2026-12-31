use std::sync::LazyLock;

use capsule_script::engine::DescribedFunctions as _;
use rhai::{Engine, INT};

/// Steps of a move.
const STEP_COUNT: usize = 64;
/// Step in the middle of a move.
const MIDDLE: f32 = 32.0;
/// Spread of the bell curve that gives the speed at each step.
const SPREAD: f32 = 9.0;

/// Share of the way done after each step.
static PROGRESS: LazyLock<[f32; STEP_COUNT + 1]> = LazyLock::new(|| {
    let mut progress = [0.0; STEP_COUNT + 1];
    let mut done = 0.0;
    let mut step = 0.0;
    for share in &mut progress[1..] {
        let distance = (step - MIDDLE) / SPREAD;
        done += libm::expf(-distance * distance / 2.0);
        step += 1.0;
        *share = done;
    }
    progress.map(|share| share / done)
});

/// Gives the scripts the movement of what slides on a screen.
pub(super) fn register(engine: &mut Engine) {
    engine.describe_fn(
        "eased",
        ["tick", "ticks"],
        "Share of the way done after `tick` ticks of a move that lasts `ticks`, slow at both ends.",
        eased,
    );
}

/// Share of the way done after some ticks of a move, slow at both ends.
fn eased(tick: INT, ticks: INT) -> f32 {
    if tick >= ticks {
        return 1.0;
    }
    let step = STEP_COUNT as INT / ticks * tick;
    let step = usize::try_from(step).unwrap_or(0);
    PROGRESS[step.min(STEP_COUNT)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_is_slow_at_both_ends() {
        let shares: Vec<f32> = (0..=16).map(|tick| eased(tick, 16)).collect();
        assert_eq!((shares[0], shares[16]), (0.0, 1.0));
        assert!(shares.is_sorted());
        assert!((shares[8] - 0.5).abs() < 0.03);
        assert!(shares[1] < 0.01);
        assert!(shares[15] > 0.99);
    }

    #[test]
    fn a_move_without_ticks_is_over() {
        assert_eq!(eased(0, 0), 1.0);
        assert_eq!(eased(-3, 16), 0.0);
    }
}
