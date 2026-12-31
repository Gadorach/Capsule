//! The preparation of a versus battle by one to four players.

use capsule_content::definition::battle::{BattlePlan, TeamPlan};
use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenRequest;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use rhai::Map;

use super::local_players::{FILE, LocalPlayers, cost_of};
use super::screen_run::{ScreenRun, saved_with, shelves};

const VERSUS: &str = "versus";
/// Ticks each page takes to let the players choose.
const OPENING: usize = 110;
const PAGE: usize = 120;

/// Players who prepare a battle together.
struct Versus(LocalPlayers);

impl Versus {
    fn open(shelf: &SceneShelf, saved: &SavedData, arguments: Map, players: usize) -> Self {
        let run = ScreenRun::open(shelf, VERSUS, saved, arguments);
        Self(LocalPlayers::open(run, players, OPENING))
    }

    fn press(&mut self, players: &[usize], button: ScreenButton, ticks: usize) {
        self.0.press(players, button, ticks);
    }

    /// Everybody joins, then keeps the places and the rules.
    fn choose_rules(&mut self) {
        let everybody: Vec<usize> = (0..self.0.players).collect();
        self.press(&everybody, ScreenButton::Confirm, PAGE);
        self.press(&[0], ScreenButton::Start, PAGE);
        self.press(&[0], ScreenButton::Start, PAGE);
    }

    /// Everybody keeps a name, a force and a stage.
    fn choose_forces(&mut self) {
        let everybody: Vec<usize> = (0..self.0.players).collect();
        for _ in 0..3 {
            self.press(&everybody, ScreenButton::Start, PAGE);
        }
    }

    /// The battle that starts, with the arguments of the screen that leads it.
    fn fight(&mut self, shelf: &SceneShelf) -> (BattlePlan, Map) {
        let (plan, screen, arguments) = self.0.fight(shelf, "battle_opening");
        assert_eq!(screen, "versus_battle");
        (plan, arguments)
    }
}

fn players_of(team: &TeamPlan) -> Vec<(bool, Option<usize>, Option<usize>)> {
    let commanders = team.commanders.iter();
    commanders
        .map(|commander| (commander.is_player, commander.port, commander.view))
        .collect()
}

#[test]
fn two_players_fight_with_the_machine_on_both_sides() {
    for shelf in shelves() {
        let mut versus = Versus::open(shelf, &saved_with("campaign", FILE), Map::new(), 2);
        versus.press(&[0], ScreenButton::Confirm, PAGE);
        versus.press(&[0], ScreenButton::Start, PAGE);
        versus.choose_rules();
        versus.choose_forces();
        let (plan, _) = versus.fight(shelf);
        let teams: Vec<_> = plan.teams.iter().map(players_of).collect();
        let machine = (false, None, None);
        assert_eq!(teams[0], [(true, Some(0), Some(0)), machine]);
        assert_eq!(teams[1], [(true, Some(1), Some(1)), machine]);
        for team in &plan.teams {
            assert!(team.has_energy && team.only_players_cost && team.outlives_squads);
            assert!(
                team.commanders
                    .iter()
                    .all(|commander| commander.start.keeps_to_stage)
            );
            assert_ne!(team.commanders[0].start.place, team.commanders[1].start.place);
            let borgs: Vec<_> = team.commanders[0]
                .squad
                .iter()
                .map(|unit| unit.borg.as_str())
                .collect();
            assert_eq!(borgs, ["pl0200", "pl0001", "pl0000"]);
            assert_eq!(team.commanders[0].squad[2].level, Some(2));
        }
    }
}

#[test]
fn four_players_have_the_quarter_of_their_place() {
    for shelf in shelves() {
        let mut versus = Versus::open(shelf, &SavedData::default(), Map::new(), 4);
        versus.press(&[0], ScreenButton::Start, PAGE);
        versus.choose_rules();
        versus.choose_forces();
        let (plan, _) = versus.fight(shelf);
        let teams: Vec<_> = plan.teams.iter().map(players_of).collect();
        assert_eq!(teams[0], [(true, Some(0), Some(0)), (true, Some(2), Some(2))]);
        assert_eq!(teams[1], [(true, Some(1), Some(1)), (true, Some(3), Some(3))]);
    }
}

#[test]
fn a_random_force_costs_what_the_energy_pays_for() {
    for shelf in shelves() {
        let mut versus = Versus::open(shelf, &saved_with("campaign", FILE), Map::new(), 1);
        versus.press(&[0], ScreenButton::Confirm, PAGE);
        versus.press(&[0], ScreenButton::Start, PAGE);
        versus.choose_rules();
        versus.press(&[0], ScreenButton::Start, PAGE);
        versus.press(&[0], ScreenButton::Left, PAGE);
        versus.press(&[0], ScreenButton::Start, PAGE);
        versus.press(&[0], ScreenButton::Start, PAGE);
        let (plan, arguments) = versus.fight(shelf);
        let setup: Map = arguments["setup"].clone().cast();
        let rules: Map = setup["rules"].clone().cast();
        let energies = rules["energies"]
            .clone()
            .into_typed_array::<i64>()
            .expect("two energies");
        for (team, energy) in plan.teams.iter().zip(energies) {
            for commander in &team.commanders {
                assert!(!commander.squad.is_empty());
                assert!(i64::from(cost_of(shelf, commander)) <= energy);
            }
        }
        let first: Map = setup["players"]
            .clone()
            .into_typed_array::<Map>()
            .expect("players")[0]
            .clone();
        assert!(first["force"].is_unit());
    }
}

#[test]
fn the_players_find_their_choices_again_after_the_battle() {
    for shelf in shelves() {
        let mut versus = Versus::open(shelf, &SavedData::default(), Map::new(), 1);
        versus.press(&[0], ScreenButton::Start, PAGE);
        versus.press(&[0], ScreenButton::Confirm, PAGE);
        versus.press(&[0], ScreenButton::Start, PAGE);
        versus.press(&[0], ScreenButton::Down, PAGE);
        versus.press(&[0], ScreenButton::Down, PAGE);
        versus.press(&[0], ScreenButton::Right, PAGE);
        versus.press(&[0], ScreenButton::Start, PAGE);
        versus.choose_forces();
        let (first, arguments) = versus.fight(shelf);

        let mut versus = Versus::open(shelf, &SavedData::default(), arguments, 1);
        versus.choose_rules();
        versus.choose_forces();
        let (second, _) = versus.fight(shelf);
        assert_eq!(first.ending, second.ending);
        assert_eq!(players_of(&first.teams[0]), players_of(&second.teams[0]));
    }
}

#[test]
fn the_players_are_asked_before_they_leave_with_a_file() {
    for shelf in shelves() {
        let mut versus = Versus::open(shelf, &SavedData::default(), Map::new(), 1);
        versus.press(&[0], ScreenButton::Cancel, PAGE);
        assert!(is_title(versus.0.run.request.as_ref()));

        let mut versus = Versus::open(shelf, &saved_with("campaign", FILE), Map::new(), 1);
        versus.press(&[0], ScreenButton::Confirm, PAGE);
        versus.press(&[0], ScreenButton::Cancel, PAGE);
        versus.press(&[0], ScreenButton::Start, PAGE);
        assert!(versus.0.run.request.is_none());
        versus.press(&[0], ScreenButton::Cancel, PAGE);
        versus.press(&[0], ScreenButton::Left, PAGE);
        versus.press(&[0], ScreenButton::Start, PAGE);
        assert!(is_title(versus.0.run.request.as_ref()));
    }
}

fn is_title(request: Option<&ScreenRequest>) -> bool {
    matches!(request, Some(ScreenRequest::Open { screen, .. }) if screen.as_str() == "title")
}
