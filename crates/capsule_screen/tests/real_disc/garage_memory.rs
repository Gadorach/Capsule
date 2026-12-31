//! What the hand of the garage changes once it has taken an empty cell, as players of the original do with its last
//! force.

use capsule_content::modification::ContentChoices;
use capsule_screen::input::ScreenButton;
use capsule_screen::shelf::SceneShelf;
use glam::Vec2;
use rhai::{INT, Map};

use super::garage::{Garage, READY, list, units};
use super::screen_run::{shelves, shelves_with};

/// Units the hand goes by at each tick when the stick is at its end.
const SPEED: f32 = 6.222_222;
/// Units from a cell of the box to the next one.
const CELL: f32 = 40.0;
/// Where the second slot of the ring is, from the first cell.
const RING: Vec2 = Vec2::new(40.0 * SPEED, -20.0 * SPEED);
const FORCES: usize = 20;
/// Ticks the ring takes to turn to the next slot.
const TURNING: usize = 10;
/// A cell that stays empty.
const EMPTY: Vec2 = Vec2::new(0.0, -4.0 * CELL);
const NINJA: Vec2 = Vec2::new(CELL, 0.0);
/// Three borgs at hand and one put away at a place that the number of the forces 2 and 10 reaches.
const BORGS: &str = r#"#{
    owned: [
        #{ number: 1, borg: "pl0600", colour: "normal", level: 0, experience: 0, is_new: false },
        #{ number: 2, borg: "pl0000", colour: "normal", level: 0, experience: 2, is_new: false },
        #{ number: 3, borg: "pl0200", colour: "black", level: 1, experience: 12, is_new: false },
    ],
    stored: [#{ number: 4, borg: "pl0001", colour: "normal", level: 3, experience: 70, is_new: true, place: 395 }],
    crystals: [#{ number: 5, borg: "pl0204", colour: "silver", part: 2, is_new: false }],
    next_number: 6,
}"#;

/// The hand over the first cell of the box, and the force that is shown.
struct Hand {
    garage: Garage,
    /// Where it is, from the first cell.
    place: Vec2,
    force: usize,
    /// Slot the ring shows where the first one was.
    first_slot: usize,
}

impl Hand {
    fn new(shelf: &SceneShelf) -> Self {
        Self {
            garage: Garage::open(shelf, BORGS, Map::new()),
            place: Vec2::ZERO,
            force: 0,
            first_slot: 0,
        }
    }

    fn go(&mut self, place: Vec2) {
        let way = place - self.place;
        let ticks = (way.abs().max_element() / SPEED).ceil();
        if ticks > 0.0 {
            self.garage.run.hold(ticks as usize, &[], way / (ticks * SPEED));
        }
        self.place = place;
        self.garage.run.wait(2);
    }

    /// Goes to a cell and presses the button that takes or puts.
    fn press_at(&mut self, place: Vec2) {
        self.go(place);
        self.garage.run.press(ScreenButton::Confirm);
    }

    /// Does the same at a slot of the force, from 1.
    fn press_at_slot(&mut self, slot: usize) {
        while self.first_slot + 2 != slot {
            self.garage.run.press(ScreenButton::ViewDown);
            self.garage.run.wait(TURNING);
            self.first_slot = (self.first_slot + 1) % 30;
        }
        self.press_at(RING);
    }

    /// Shows a force, from 1.
    fn show_force(&mut self, force: usize) {
        while self.force + 1 != force {
            self.garage.run.press(ScreenButton::CrossRight);
            self.garage.run.wait(READY / 2);
            self.force = (self.force + 1) % FORCES;
            self.first_slot = 0;
        }
    }

    fn release(&mut self) {
        self.garage.run.press(ScreenButton::Cancel);
    }

    /// Gives the ninja the number of some forces, which goes to a slot of the last one.
    fn write_with_forces(&mut self, forces: &[usize], slot: usize) {
        for &force in forces {
            self.show_force(force);
            self.press_at(NINJA);
            self.press_at_slot(2);
        }
        self.show_force(FORCES);
        self.press_at(Vec2::ZERO);
        self.press_at_slot(23);
        self.press_at(Vec2::X * 2.0 * CELL);
        self.press_at_slot(15);
        // What is before the box is now those two borgs, and goes in the place of the ninja.
        self.press_at(EMPTY);
        self.press_at(NINJA);
        self.release();
        self.press_at_slot(24);
        self.press_at_slot(slot);
        self.release();
        self.press_at(EMPTY);
        self.press_at(NINJA);
        self.release();
    }
}

/// What a borg is: its place, its number, its name, its colour, its level and its experience.
fn look(unit: &Map) -> (INT, INT, String, String, INT, INT) {
    let number = |field: &str| unit[field].as_int().expect("a number");
    let name = |field: &str| unit[field].clone().into_string().expect("a name");
    (
        number("place"),
        number("number"),
        name("borg"),
        name("colour"),
        number("level"),
        number("experience"),
    )
}

fn borg(
    place: INT,
    number: INT,
    name: &str,
    colour: &str,
    level: INT,
    experience: INT,
) -> (INT, INT, String, String, INT, INT) {
    (
        place,
        number,
        name.to_owned(),
        colour.to_owned(),
        level,
        experience,
    )
}

#[test]
fn a_borg_becomes_the_one_whose_number_its_forces_write() {
    for shelf in shelves() {
        let mut hand = Hand::new(shelf);
        // 0x0615 is written by the forces 1, 3, 5, 10 and 11.
        hand.write_with_forces(&[1, 3, 5, 10, 11], 15);
        let kept = hand.garage.leave().0;
        let owned: Vec<_> = list(&kept, "owned").iter().map(look).collect();
        assert_eq!(
            owned,
            [
                borg(0, 1, "pl0600", "normal", 0, 0),
                borg(1, 2, "pl0615", "normal", 0, 2),
                borg(2, 3, "pl0200", "black", 1, 12),
            ]
        );
        let stored: Vec<_> = list(&kept, "stored").iter().map(look).collect();
        assert_eq!(stored, [borg(395, 4, "pl0001", "normal", 3, 70)]);
        let crystals = list(&kept, "crystals");
        assert_eq!(crystals.len(), 1);
        assert_eq!(crystals[0]["part"].as_int(), Ok(2));
        // What was before the box was in the sixteen first forces, and the last one still has the two borgs.
        let forces: Vec<_> = list(&kept, "forces").iter().map(units).collect();
        assert!(forces[..16].iter().all(|force| *force == [2]), "{forces:?}");
        assert!(forces[16..19].iter().all(Vec::is_empty), "{forces:?}");
        assert_eq!(forces[19], [3, 1]);
        assert_eq!(kept["next_number"].as_int(), Ok(6));
    }
}

#[test]
fn a_borg_takes_the_colour_and_the_level_its_forces_write() {
    for shelf in shelves() {
        let mut hand = Hand::new(shelf);
        // 514 is the third level in gold.
        hand.write_with_forces(&[2, 10], 16);
        let kept = hand.garage.leave().0;
        let owned = list(&kept, "owned");
        assert_eq!(look(&owned[1]), borg(1, 2, "pl0000", "gold", 2, 2));
    }
}

#[test]
fn what_a_borg_has_learnt_keeps_its_sign() {
    for shelf in shelves() {
        let mut hand = Hand::new(shelf);
        // The sixteen first forces write -1 in the first half of it.
        hand.write_with_forces(&(1..=16).collect::<Vec<_>>(), 19);
        let kept = hand.garage.leave().0;
        let owned = list(&kept, "owned");
        assert_eq!(look(&owned[1]), borg(1, 2, "pl0000", "normal", 0, -65_534));
    }
}

#[test]
fn an_empty_cell_gives_nothing_once_the_player_does_not_want_it() {
    let mut choices = ContentChoices::default();
    choices
        .additions
        .insert("twentieth_force".parse().expect("a valid name"), false);
    for (shelves, sounds) in [(shelves(), 1), (&shelves_with("none", &choices)[..], 0)] {
        for shelf in shelves {
            let mut hand = Hand::new(shelf);
            let mut heard = || {
                hand.go(EMPTY);
                hand.garage.run.take_sounds();
                hand.garage.run.press(ScreenButton::Confirm);
                let heard = hand.garage.run.take_sounds().len();
                hand.release();
                hand.show_force(FORCES);
                hand.press_at(Vec2::ZERO);
                hand.press_at_slot(23);
                heard
            };
            // The empty slots of the last force say that what is before the box is in every force.
            assert_eq!([heard(), heard()], [0, sounds]);
        }
    }
}
