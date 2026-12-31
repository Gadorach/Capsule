//! What the two borgs that fight before the title hold, and how they go.

use capsule_screen::saved::SavedData;
use capsule_simulation::battle::ShownBorg;
use rhai::{Dynamic, Map};

use super::screen_run::{ScreenRun, shelves};

const OPENING: &str = "opening";
/// Argument that starts with the fight.
const SKIPS_LOGOS: &str = "skips_logos";
/// Ticks longer than the fight.
const FIGHT: usize = 3000;
const NINJA: &str = "pl000a";
const ROBOT: &str = "pl0615";

/// Everything the borgs that are seen show, one list for each different moment.
fn moments<Seen: PartialEq>(run: &mut ScreenRun, see: impl Fn(&ShownBorg) -> Seen) -> Vec<Vec<Seen>> {
    let mut moments = Vec::new();
    for _ in 0..FIGHT {
        run.wait(1);
        if run.request.is_some() {
            break;
        }
        let seen = run.read_visible_borgs(&see);
        if moments.last() != Some(&seen) {
            moments.push(seen);
        }
    }
    moments
}

fn name(borg: &ShownBorg) -> String {
    borg.unit().spawn().profile.id.to_string()
}

#[test]
fn the_borgs_come_one_after_the_other_and_go_together() {
    for shelf in shelves() {
        let arguments = Map::from([(SKIPS_LOGOS.into(), Dynamic::TRUE)]);
        let mut run = ScreenRun::open(shelf, OPENING, &SavedData::default(), arguments);
        let mut seen = moments(&mut run, name);
        for names in &mut seen {
            names.sort();
        }
        assert_eq!(seen.first(), Some(&Vec::new()));
        assert_eq!(seen.last(), Some(&Vec::new()));
        assert!(
            seen.contains(&vec![NINJA.to_owned(), ROBOT.to_owned()]),
            "{seen:?}"
        );
    }
}

#[test]
fn the_ninja_puts_its_blade_away_before_it_goes() {
    for shelf in shelves() {
        let arguments = Map::from([(SKIPS_LOGOS.into(), Dynamic::TRUE)]);
        let mut run = ScreenRun::open(shelf, OPENING, &SavedData::default(), arguments);
        // The things it holds once, then those that are copies of a part.
        let things = |borg: &ShownBorg| {
            let pose = borg.pose();
            (name(borg), pose.held_parts.len(), pose.pose.copies().len())
        };
        let seen = moments(&mut run, things).into_iter().flatten();
        let of_ninja: Vec<_> = seen.filter(|(name, ..)| name == NINJA).collect();
        let (_, armed, copies) = of_ninja.first().expect("a ninja");
        assert_eq!(*copies, 0);
        // The blade only changes places.
        assert_eq!(
            of_ninja.last(),
            Some(&(NINJA.to_owned(), armed - 1, 1)),
            "{of_ninja:?}"
        );
    }
}
