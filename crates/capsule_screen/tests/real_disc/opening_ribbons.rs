//! What the two borgs leave behind them before the title.

use capsule_screen::saved::SavedData;
use rhai::{Dynamic, Map};

use super::screen_run::{ScreenRun, shelves};

const OPENING: &str = "opening";
/// Argument that starts with the fight.
const SKIPS_LOGOS: &str = "skips_logos";
/// Ticks longer than the fight.
const FIGHT: usize = 3000;

#[test]
fn the_borgs_leave_ribbons_when_they_come_in_and_when_they_finish() {
    for shelf in shelves() {
        let arguments = Map::from([(SKIPS_LOGOS.into(), Dynamic::TRUE)]);
        let mut run = ScreenRun::open(shelf, OPENING, &SavedData::default(), arguments);
        let mut seen = vec![run.ribbons()];
        for _ in 0..FIGHT {
            run.wait(1);
            if run.request.is_some() {
                break;
            }
            let ribbons = run.ribbons();
            if seen.last() != Some(&ribbons) {
                seen.push(ribbons);
            }
        }
        assert_eq!(seen, [0, 2, 1, 2, 1, 2, 1, 0, 2, 0]);
    }
}
