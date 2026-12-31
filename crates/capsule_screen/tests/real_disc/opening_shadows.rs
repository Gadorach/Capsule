//! The shadows of the two borgs that fight before the title.

use capsule_screen::saved::SavedData;
use rhai::{Dynamic, Map};

use super::screen_run::{ScreenRun, shelves};

const OPENING: &str = "opening";
/// Argument that starts with the fight.
const SKIPS_LOGOS: &str = "skips_logos";
/// Ticks longer than the fight.
const FIGHT: usize = 3000;
/// A shadow for each foot of the two borgs.
const FEET: usize = 4;

#[test]
fn the_borgs_only_have_shadows_on_the_desk() {
    for shelf in shelves() {
        let arguments = Map::from([(SKIPS_LOGOS.into(), Dynamic::TRUE)]);
        let mut run = ScreenRun::open(shelf, OPENING, &SavedData::default(), arguments);
        let mut shadows = Vec::new();
        for _ in 0..FIGHT {
            run.wait(1);
            if run.request.is_some() {
                break;
            }
            shadows.push(run.cut_pictures());
        }
        let first = shadows.iter().position(|&count| count > 0).expect("shadows");
        let last = shadows.iter().rposition(|&count| count > 0).expect("shadows");
        assert_eq!(shadows.iter().max(), Some(&FEET));
        // They fight in the room, jump on the desk, then leave the logo alone.
        assert!(
            first > shadows.len() / 4 && last < shadows.len() * 3 / 4,
            "{first} {last}"
        );
    }
}
