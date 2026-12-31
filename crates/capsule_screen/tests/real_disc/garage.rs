//! The garage.

use capsule_screen::input::ScreenButton;
use capsule_screen::player::{ScreenOpening, ScreenRequest};
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use glam::Vec2;
use rhai::{Array, Dynamic, INT, Map};

use super::screen_run::{ScreenRun, saved_with, script_value, shelves};

const GARAGE: &str = "garage";
/// Ticks a page or a menu takes to be ready.
pub const READY: usize = 60;
/// Ticks the hand takes from the first two places of the box to the second slot of the ring.
const FROM_FIRST_PLACE: usize = 40;
const FROM_SECOND_PLACE: usize = 30;
/// Ticks longer than the hand takes to go from side to side of a picture three times as wide as the original.
const TO_RIGHT_SIDE: usize = 400;
const RIGHT: Vec2 = Vec2::X;
const DOWN: Vec2 = Vec2::NEG_Y;
/// Three borgs at hand, the second one being the strongest, two put away and a part, without any force.
const BORGS: &str = r#"#{
    owned: [
        #{ number: 1, borg: "pl0000", colour: "normal", level: 0, experience: 0, is_new: false },
        #{ number: 2, borg: "pl0008", colour: "gold", level: 3, experience: 70, is_new: false },
        #{ number: 3, borg: "pl0200", colour: "normal", level: 1, experience: 12, is_new: false },
    ],
    stored: [
        #{ number: 4, borg: "pl0001", colour: "normal", level: 0, experience: 0, is_new: false },
        #{ number: 5, borg: "pl0003", colour: "silver", level: 5, experience: 160, is_new: false },
    ],
    crystals: [#{ number: 6, borg: "pl0204", colour: "normal", part: 1, is_new: false }],
    next_number: 7,
}"#;

pub struct Garage {
    pub run: ScreenRun,
}

impl Garage {
    pub fn open(shelf: &SceneShelf, kept: &str, arguments: Map) -> Self {
        let mut run = ScreenRun::open(shelf, GARAGE, &saved_with("campaign", kept), arguments);
        run.wait(READY);
        Self { run }
    }

    /// Opens it in a picture that shows more than the one of the original.
    fn open_in(shelf: &SceneShelf, kept: &str, spread: Vec2) -> Self {
        let mut run = ScreenRun::begin(
            shelf,
            ScreenOpening {
                saved: saved_with("campaign", kept).into(),
                spread,
                ..ScreenOpening::new(GARAGE.parse().expect("a valid name"), 1)
            },
        );
        run.wait(READY);
        Self { run }
    }

    pub fn press(&mut self, button: ScreenButton) {
        self.run.press(button);
        self.run.wait(READY);
    }

    /// Goes down in a menu, then chooses.
    pub fn choose(&mut self, line: usize) {
        for _ in 0..line {
            self.run.press(ScreenButton::Down);
        }
        self.press(ScreenButton::Confirm);
    }

    /// Carries the first borg of the box to the second slot of the ring.
    fn fill_second_slot(&mut self) {
        self.run.press(ScreenButton::Confirm);
        self.reach_ring(FROM_FIRST_PLACE);
    }

    /// Takes the first borg of the list of those at hand, and puts it in the ring from its place.
    fn take_first_of_list(&mut self, ticks: usize) {
        self.press(ScreenButton::Other);
        self.choose(0);
        self.press(ScreenButton::Confirm);
        self.reach_ring(ticks);
    }

    fn reach_ring(&mut self, ticks: usize) {
        self.run.hold(ticks, &[], RIGHT);
        self.run.hold(20, &[], DOWN);
        self.run.wait(2);
        self.run.press(ScreenButton::Confirm);
    }

    /// Leaves, and gives what the player keeps.
    pub fn leave(mut self) -> (Map, Option<ScreenRequest>) {
        self.run.press(ScreenButton::Start);
        self.run.wait(READY + READY);
        let kept = self
            .run
            .saved
            .get("campaign")
            .expect("the garage keeps what it changes");
        (kept.cast(), self.run.request)
    }
}

pub fn list(kept: &Map, name: &str) -> Vec<Map> {
    let list: Array = kept[name].clone().cast();
    list.into_iter().map(Dynamic::cast).collect()
}

pub fn units(force: &Map) -> Vec<INT> {
    let units: Array = force["units"].clone().cast();
    units.into_iter().map(Dynamic::cast).collect()
}

#[test]
fn the_garage_opens_without_any_save() {
    for shelf in shelves() {
        let mut run = ScreenRun::open(shelf, GARAGE, &SavedData::default(), Map::new());
        run.wait(READY);
        run.press(ScreenButton::Start);
        run.wait(READY + READY);
        assert!(
            matches!(run.request, Some(ScreenRequest::Open { screen, .. }) if screen.as_str() == "title")
        );
        assert!(run.saved.get("campaign").is_some());
    }
}

#[test]
fn a_borg_the_hand_puts_in_the_ring_joins_the_force() {
    for shelf in shelves() {
        let mut garage = Garage::open(shelf, BORGS, Map::new());
        garage.fill_second_slot();
        let (kept, _) = garage.leave();
        let forces = list(&kept, "forces");
        assert_eq!(forces.len(), 20);
        assert_eq!(units(&forces[0]), [1]);
        assert!(forces[0]["name"].is_string());
        assert!(forces[1]["name"].is_unit() && units(&forces[1]).is_empty());
    }
}

#[test]
fn the_hand_reaches_the_ring_where_a_high_picture_shows_it() {
    for shelf in shelves() {
        let mut garage = Garage::open_in(shelf, BORGS, Vec2::new(1.0, 2.0));
        garage.run.press(ScreenButton::Confirm);
        garage.run.hold(22, &[], RIGHT);
        garage.run.hold(47, &[], DOWN);
        garage.run.wait(2);
        garage.run.press(ScreenButton::Confirm);
        let (kept, _) = garage.leave();
        assert_eq!(units(&list(&kept, "forces")[0]), [1]);
    }
}

#[test]
fn the_hand_reaches_the_same_slots_whatever_the_width_of_the_picture() {
    for shelf in shelves() {
        let slots = |width: f32| {
            let mut garage = Garage::open_in(shelf, BORGS, Vec2::new(width, 1.0));
            garage.run.hold(TO_RIGHT_SIDE, &[], RIGHT);
            let mut slot = || {
                garage.run.hold(4, &[], DOWN);
                let memory = garage.run.memory().clone().cast::<Map>();
                memory["slot"].as_int().expect("a slot of the ring")
            };
            (0..12).map(|_| slot()).collect::<Vec<_>>()
        };
        let original = slots(1.0);
        assert!(original.iter().any(|slot| *slot > 0));
        assert_eq!(slots(1.4), original);
        assert_eq!(slots(3.2), original);
    }
}

#[test]
fn a_player_without_any_force_stays() {
    for shelf in shelves() {
        let mut garage = Garage::open(shelf, BORGS, Map::new());
        garage.press(ScreenButton::Start);
        garage.press(ScreenButton::Confirm);
        assert!(garage.run.request.is_none());
        garage.fill_second_slot();
        assert!(garage.leave().1.is_some());
    }
}

#[test]
fn a_force_is_copied_named_and_disbanded() {
    for shelf in shelves() {
        let mut garage = Garage::open(shelf, BORGS, Map::new());
        garage.fill_second_slot();
        // The copy is shown once it is made.
        garage.press(ScreenButton::Other);
        garage.choose(2);
        garage.press(ScreenButton::Other);
        garage.choose(1);
        garage.run.press(ScreenButton::Confirm);
        garage.run.press(ScreenButton::Confirm);
        garage.press(ScreenButton::Start);
        garage.run.wait(READY);
        garage.run.press(ScreenButton::CrossLeft);
        garage.run.wait(READY);
        garage.press(ScreenButton::Other);
        garage.choose(3);
        let (kept, _) = garage.leave();
        let forces = list(&kept, "forces");
        assert_eq!([units(&forces[0]), units(&forces[1])], [vec![], vec![1]]);
        let name = forces[1]["name"].clone().into_string().expect("a name");
        assert_eq!(name.chars().count(), 2);
        assert_eq!(kept["force"].as_int(), Ok(0));
    }
}

#[test]
fn a_borg_put_away_leaves_the_force_and_comes_back() {
    for shelf in shelves() {
        let mut garage = Garage::open(shelf, BORGS, Map::new());
        garage.fill_second_slot();
        // The hand goes back over the slot, whose borg goes to the warehouse.
        garage.press(ScreenButton::Other);
        garage.choose(4);
        garage.press(ScreenButton::Start);
        garage.press(ScreenButton::Confirm);
        assert!(garage.run.request.is_none(), "the force is empty");
        garage.press(ScreenButton::Next);
        garage.press(ScreenButton::Confirm);
        garage.choose(0);
        garage.press(ScreenButton::Previous);
        garage.take_first_of_list(FROM_FIRST_PLACE);
        let (kept, _) = garage.leave();
        assert_eq!([list(&kept, "owned").len(), list(&kept, "stored").len()], [3, 2]);
        assert_eq!(units(&list(&kept, "forces")[0]), [1]);
    }
}

#[test]
fn what_is_thrown_away_is_lost_after_a_confirmation() {
    for shelf in shelves() {
        let mut garage = Garage::open(shelf, BORGS, Map::new());
        garage.fill_second_slot();
        garage.press(ScreenButton::Next);
        // The confirmation starts on the refusal.
        garage.press(ScreenButton::Confirm);
        garage.choose(1);
        garage.press(ScreenButton::Confirm);
        garage.press(ScreenButton::Confirm);
        garage.choose(1);
        garage.run.press(ScreenButton::Up);
        garage.press(ScreenButton::Confirm);
        garage.press(ScreenButton::Next);
        garage.press(ScreenButton::Confirm);
        garage.press(ScreenButton::Confirm);
        garage.run.press(ScreenButton::Up);
        garage.press(ScreenButton::Confirm);
        let (kept, _) = garage.leave();
        assert_eq!(list(&kept, "stored").len(), 1);
        assert!(list(&kept, "crystals").is_empty());
        assert_eq!(list(&kept, "owned").len(), 3);
    }
}

#[test]
fn a_borg_chosen_in_the_list_goes_to_the_hand() {
    for shelf in shelves() {
        let mut garage = Garage::open(shelf, BORGS, Map::new());
        garage.press(ScreenButton::Other);
        garage.choose(0);
        // The strongest borg comes first once the list is sorted by level.
        garage.press(ScreenButton::Other);
        garage.choose(0);
        garage.press(ScreenButton::Cancel);
        garage.take_first_of_list(FROM_SECOND_PLACE);
        let (kept, _) = garage.leave();
        assert_eq!(units(&list(&kept, "forces")[0]), [2]);
    }
}

#[test]
fn the_sheets_of_a_borg_and_of_a_part_are_visited() {
    for shelf in shelves() {
        let mut garage = Garage::open(shelf, BORGS, Map::new());
        garage.press(ScreenButton::Extra);
        let Some(ScreenRequest::Visit { screen, arguments }) = garage.run.request.take() else {
            panic!("the garage visits no sheet");
        };
        let mut sheet = ScreenRun::open(shelf, screen.as_str(), &garage.run.saved, arguments);
        sheet.wait(READY);
        for button in [
            ScreenButton::Right,
            ScreenButton::Right,
            ScreenButton::Left,
            ScreenButton::Confirm,
            ScreenButton::Extra,
        ] {
            sheet.press(button);
        }
        sheet.hold(200, &[ScreenButton::ViewUp, ScreenButton::ViewRight], Vec2::ZERO);
        assert!(sheet.request.is_none());
        sheet.press(ScreenButton::Cancel);
        sheet.wait(READY);
        assert!(matches!(sheet.request, Some(ScreenRequest::Close)));

        // The parts are two pages further.
        garage.run.wait(READY);
        garage.press(ScreenButton::Previous);
        garage.press(ScreenButton::Extra);
        let Some(ScreenRequest::Visit { screen, arguments }) = garage.run.request.take() else {
            panic!("the garage visits no sheet of a part");
        };
        let mut sheet = ScreenRun::open(shelf, screen.as_str(), &garage.run.saved, arguments);
        sheet.wait(READY);
        sheet.press(ScreenButton::Cancel);
        sheet.wait(READY);
        assert!(matches!(sheet.request, Some(ScreenRequest::Close)));
    }
}

#[test]
fn the_garage_goes_back_to_the_campaign_that_opened_it() {
    for shelf in shelves() {
        let arguments = script_value(
            r#"#{ limit: 100, back: #{ screen: "campaign", arguments: #{ mode: "continue" } } }"#,
        )
        .cast();
        let mut garage = Garage::open(shelf, BORGS, arguments);
        garage.fill_second_slot();
        let (_, request) = garage.leave();
        let Some(ScreenRequest::Open { screen, arguments }) = request else {
            panic!("the garage opens nothing");
        };
        assert_eq!(screen.as_str(), "campaign");
        assert_eq!(arguments["mode"].clone().into_string().as_deref(), Ok("continue"));
    }
}
