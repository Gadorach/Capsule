//! The choice of the force that fights in the campaign.

use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenRequest;
use capsule_screen::shelf::SceneShelf;
use rhai::{Array, INT, Map};

use super::screen_run::{ScreenRun, saved_with, script_value, shelves};

const FORCE_CHOICE: &str = "force_choice";
/// Ticks the screen takes to let the player choose, and to go away.
const READY: usize = 90;
const LEAVING: usize = 120;
const COLOUR: &str = "normal";
const BORGS: [&str; 3] = ["pl0000", "pl0001", "pl0200"];
/// Three forces of which the second is empty, the first one being the one that fights.
const FORCES: &str = r#"#{
    owned: [
        #{ number: 1, borg: "pl0000", colour: "normal", level: 2, experience: 40, is_new: false },
        #{ number: 2, borg: "pl0001", colour: "normal", level: 0, experience: 0, is_new: false },
        #{ number: 3, borg: "pl0200", colour: "normal", level: 0, experience: 0, is_new: false },
    ],
    stored: [],
    crystals: [],
    next_number: 4,
    forces: [#{ name: "A", units: [1, 2, 3] }, #{ name: (), units: [] }, #{ name: "B", units: [3] }],
    force: 0,
}"#;

/// The energy the first borgs of the first force take.
fn energy_of(shelf: &SceneShelf, count: usize) -> INT {
    BORGS[..count]
        .iter()
        .map(|borg| {
            let borg = borg.parse().expect("a valid name");
            INT::from(shelf.library().borgs[&borg].energy_cost[COLOUR])
        })
        .sum()
}

struct ForceChoice {
    run: ScreenRun,
}

impl ForceChoice {
    fn open(shelf: &SceneShelf, energy: INT) -> Self {
        let arguments = script_value(&format!(
            r#"#{{ mission: "mission_146", energy: {energy}, back: #{{ mode: "back" }} }}"#
        ));
        let mut run = ScreenRun::open(
            shelf,
            FORCE_CHOICE,
            &saved_with("campaign", FORCES),
            arguments.cast(),
        );
        run.wait(READY);
        Self { run }
    }

    /// Presses a button, and gives the screen that opens with its arguments.
    fn leave_with(&mut self, button: ScreenButton) -> Option<(String, Map)> {
        self.run.press(button);
        self.run.wait(LEAVING);
        match self.run.request.take()? {
            ScreenRequest::Open { screen, arguments } => Some((screen.to_string(), arguments)),
            other => panic!("another request: {other:?}"),
        }
    }

    /// The force that fights, from the first one.
    fn force(&self) -> INT {
        let kept: Map = self
            .run
            .saved
            .get("campaign")
            .expect("the player keeps something")
            .cast();
        kept["force"].as_int().expect("a number")
    }
}

fn squad(battle: &Map) -> Vec<String> {
    let squad: Array = battle["squad"].clone().cast();
    squad
        .into_iter()
        .map(|unit| unit.cast::<Map>()["borg"].to_string())
        .collect()
}

#[test]
fn a_force_fights_with_what_the_energy_pays_for() {
    for shelf in shelves() {
        for count in 1..=BORGS.len() {
            let mut choice = ForceChoice::open(shelf, energy_of(shelf, count));
            let (screen, battle) = choice
                .leave_with(ScreenButton::Confirm)
                .expect("the battle starts");
            assert_eq!(screen, "campaign_versus");
            assert_eq!(battle["mission"].to_string(), "mission_146");
            assert_eq!(battle["port"].as_int(), Ok(0));
            assert_eq!(squad(&battle), BORGS[..count]);
            assert_eq!(choice.force(), 0);
        }
    }
}

#[test]
fn a_force_whose_first_borg_costs_too_much_is_refused() {
    for shelf in shelves() {
        let mut choice = ForceChoice::open(shelf, energy_of(shelf, 1) - 1);
        assert!(choice.leave_with(ScreenButton::Confirm).is_none());
        assert!(choice.leave_with(ScreenButton::Start).is_none());
        assert!(choice.leave_with(ScreenButton::Cancel).is_some());
    }
}

#[test]
fn the_empty_forces_are_not_shown() {
    for shelf in shelves() {
        for side in [ScreenButton::Left, ScreenButton::Right] {
            let mut choice = ForceChoice::open(shelf, energy_of(shelf, BORGS.len()));
            choice.run.press(side);
            let (_, battle) = choice.leave_with(ScreenButton::Start).expect("the battle starts");
            assert_eq!(squad(&battle), BORGS[2..]);
            assert_eq!(choice.force(), 2);
        }
    }
}

#[test]
fn the_player_can_go_back_or_change_the_forces() {
    for shelf in shelves() {
        let energy = energy_of(shelf, 1);
        let mut choice = ForceChoice::open(shelf, energy);
        choice.run.press(ScreenButton::Right);
        let (screen, arguments) = choice
            .leave_with(ScreenButton::Cancel)
            .expect("the campaign opens");
        assert_eq!(screen, "campaign");
        assert_eq!(arguments["mode"].to_string(), "back");

        let mut choice = ForceChoice::open(shelf, energy);
        choice.run.press(ScreenButton::Right);
        let (screen, arguments) = choice.leave_with(ScreenButton::Extra).expect("the garage opens");
        assert_eq!(screen, "garage");
        assert_eq!(arguments["limit"].as_int(), Ok(energy));
        assert_eq!(choice.force(), 2);
        let back: Map = arguments["back"].clone().cast();
        assert_eq!(back["screen"].to_string(), FORCE_CHOICE);
        let arguments: Map = back["arguments"].clone().cast();
        assert_eq!(arguments["energy"].as_int(), Ok(energy));
    }
}
