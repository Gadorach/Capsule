//! The borgs the player looks at, and their poses.

use std::sync::Arc;

use capsule_content::definition::common::DefinitionId;
use capsule_screen::input::ScreenButton;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::{BorgOnShow, SceneShelf};
use capsule_simulation::battle::ShownBorg;
use glam::Affine3A;
use rayon::prelude::*;
use rhai::Map;

use super::screen_run::{ScreenRun, libraries, script_value, shelves};

const SHEET: &str = "borg_sheet";
/// The numbers of the borgs.
const LIST: &str = "borg_list";
const NINJA: &str = "pl0000";
const GUNMAN: &str = "pl0100";
/// A machine whose pose is never shown.
const STILL: &str = "pl0619";
const STANCE: &str = "idle";
const POSE: &str = "victory";
/// Ticks the sheet takes to open.
const READY: usize = 40;
/// Ticks in which every borg is well into its pose.
const POSE_TICKS: usize = 90;
/// Slots of the hands.
const HANDS: [usize; 2] = [7, 11];

fn id(name: &str) -> DefinitionId {
    name.parse().expect("a valid name")
}

/// The sheet of a borg.
fn sheet(shelf: &SceneShelf, borg: &str) -> ScreenRun {
    let written = format!(
        r#"#{{
            thing: #{{ borg: "{borg}", colour: "normal", level: 0, experience: 0 }},
            is_crystal: false,
            is_owner: false,
        }}"#
    );
    let arguments: Map = script_value(&written).cast();
    let mut run = ScreenRun::open(shelf, SHEET, &SavedData::default(), arguments);
    run.wait(READY);
    run
}

/// What the borg of a sheet shows at each tick of its pose.
fn posed<Seen>(run: &mut ScreenRun, see: impl Fn(&ShownBorg) -> Seen) -> Vec<Seen> {
    run.press(ScreenButton::Confirm);
    let ticks = (0..POSE_TICKS).map(|_| {
        run.wait(1);
        run.read_borg(&see).expect("a borg")
    });
    ticks.collect()
}

#[test]
fn every_form_of_a_borg_has_a_sheet() {
    for shelf in shelves() {
        let borgs = shelf.library().borgs.iter();
        let forms: Vec<_> = borgs.filter(|(_, borg)| borg.form_of.is_some()).collect();
        assert!(!forms.is_empty());
        for (form, _) in forms {
            assert!(sheet(shelf, form.as_str()).read_borg(|_| ()).is_some(), "{form}");
        }
    }
}

#[test]
fn a_borg_that_is_in_no_list_has_a_sheet() {
    for mut library in libraries() {
        let list = library.free_tables.get_mut(&id(LIST)).expect("the list");
        assert!(list.values.remove(NINJA).is_some());
        let shelf = SceneShelf::new(Arc::new(library));
        assert!(sheet(&shelf, NINJA).read_borg(|_| ()).is_some());
    }
}

#[test]
fn a_ninja_puts_its_sword_away_in_its_pose() {
    for shelf in shelves() {
        let mut run = sheet(shelf, NINJA);
        // The things it holds once, then those that are copies of a part.
        let things = |borg: &ShownBorg| {
            let pose = borg.pose();
            (pose.held_parts.len(), pose.pose.copies().len())
        };
        let (armed, copies) = run.read_borg(things).expect("a borg");
        assert_eq!(copies, 0);
        let seen = posed(&mut run, things);
        assert_eq!(seen.first(), Some(&(armed, 0)));
        // The sword only changes places.
        assert_eq!(seen.last(), Some(&(armed - 1, 1)));
        assert!(
            seen.iter().all(|(held, copies)| held + copies == armed),
            "{seen:?}"
        );
    }
}

#[test]
fn a_gunman_takes_its_gun_to_shoot_in_its_pose() {
    for shelf in shelves() {
        let mut run = sheet(shelf, GUNMAN);
        let is_drawn = |borg: &ShownBorg| {
            let gun = borg.unit().state().part_changes.get("gun");
            gun.and_then(|gun| gun.joint)
                .is_some_and(|joint| HANDS.contains(&joint))
        };
        assert_eq!(run.read_borg(is_drawn), Some(false));
        let seen = posed(&mut run, is_drawn);
        assert!(seen.contains(&true), "{seen:?}");
    }
}

#[test]
fn every_borg_can_be_looked_at_in_all_its_colours() {
    for shelf in shelves() {
        let library = shelf.library();
        let rules = library.rules.keys().next().expect("rules");
        library.borgs.par_iter().for_each(|(id, borg)| {
            for colour in borg.appearances.keys() {
                let shown = BorgOnShow {
                    borg: id.clone(),
                    colour: colour.clone(),
                    movement: STANCE.to_owned(),
                    movement_of: None,
                    rules: rules.clone(),
                };
                let (_, scene, mut shown) = shelf
                    .borg(&shown)
                    .unwrap_or_else(|error| panic!("{id} {colour} {error:?}"));
                let joints = &scene.model.skeleton.joints;
                for movement in [STANCE, POSE] {
                    if !borg.sequences.contains_key(movement) {
                        continue;
                    }
                    shown.play(movement).expect("no script fails");
                    for tick in 0..POSE_TICKS {
                        shown.advance(Affine3A::IDENTITY).expect("no script fails");
                        for held in &shown.pose().held_parts {
                            assert!(
                                joints.iter().any(|joint| joint.part == *held),
                                "{id} {colour} {movement} tick {tick}: no part {held}"
                            );
                        }
                    }
                }
            }
        });
    }
}

#[test]
fn only_the_borgs_that_show_their_pose_have_it() {
    for shelf in shelves() {
        let borgs = &shelf.library().borgs;
        assert!(borgs[&id(NINJA)].sequences.contains_key(POSE));
        assert!(!borgs[&id(STILL)].sequences.contains_key(POSE));
    }
}
