//! The portraits that cross the screen when the team of the player shows its burst.

use capsule_content::library::ContentLibrary;
use capsule_rehearsal::game::RehearsedGame as _;
use capsule_rehearsal::game::memory::{list, part};
use capsule_simulation::battle::UnitThreads;

use super::played_session::PlayedSession;
use crate::input::ControlPorts;
use crate::tested_discs::{discs, library};

/// Ticks between two presses of the button that attacks.
const ATTACK_TICKS: u32 = 20;
/// Ticks after which the team should have shown its burst.
const LONGEST_WAIT: u32 = 20_000;

/// The request of a battle with an ally, or with nobody.
fn request(ally: u32) -> String {
    let squad = if ally == 0 { "[]" } else { r#"["pl0000"]"# };
    format!(
        r#"#{{
            mission: "mission_146", level: 0, time: 0, mode: "play", name: "",
            squad: [#{{ number: 1, borg: "pl0b00", colour: "normal", level: 9 }}],
            ally: {ally}, ally_skill: 0, ally_squad: {squad},
        }}"#
    )
}

/// A battle of the challenge, whose units nobody known leads.
const CHALLENGE: &str = r#"#{
    plan: #{
        stage: "st00", obstacles: 0,
        teams: [
            #{ has_energy: true, commanders: [#{
                is_player: true, port: 0, view: 0,
                squad: [#{ borg: "pl0b00", colour: "normal", level: 9 }],
                start: #{ place: [0.0, 0.0, 300.0] },
            }] },
            #{ has_energy: true, commanders: [#{
                skill: 0, squad: [#{ borg: "pl0000", colour: "normal", level: 0 }],
                start: #{ place: [0.0, 0.0, -300.0] },
            }] },
        ],
        ending: #{ time_out: "draw", time: 18000 },
    },
    number: 1, names: ["", "", "", ""], next: "challenge_battle",
    arguments: #{ run: #{
        course: 0, round: 0, ticks: 0, stage: "st00",
        players: [#{ port: 0, view: 0, name: "", squad: [], points: 0, defeated: [] }],
    } },
}"#;

/// The first hit fills the gauge of the burst, which one unit can start.
fn eager(mut library: ContentLibrary) -> ContentLibrary {
    for rules in library.rules.values_mut() {
        rules.burst.full = 1.0;
        rules.burst.callers = 1;
    }
    library
}

/// Goes on until the team of the player shows its burst, with one that is about to.
fn play_to_burst(game: &mut PlayedSession) {
    let shown = (0..LONGEST_WAIT).any(|tick| {
        play_eagerly(game, tick);
        game.view().is_some_and(|battle| battle.report().stands_still)
    });
    assert!(shown, "no burst");
}

/// Goes on by one tick with a player who only attacks and bursts.
fn play_eagerly(game: &mut PlayedSession, tick: u32) {
    let mut ports = ControlPorts::default();
    let player = ports.plug(0).expect("a controller");
    player.attack = tick.is_multiple_of(ATTACK_TICKS);
    player.burst = !player.attack;
    game.play(&ports).unwrap_or_else(|error| panic!("{error:?}"));
}

/// Places of the portraits at each tick of the first show.
fn shown_places(game: &mut PlayedSession) -> Vec<Vec<f32>> {
    play_to_burst(game);
    let mut places = Vec::new();
    for tick in 0..LONGEST_WAIT {
        let slides = list(game.memory(), &["lead", "portraits", "slides"]);
        let places_now = slides.iter().map(|slide| part(slide, &["x"]).as_float());
        places.push(places_now.map(|x| x.expect("a place")).collect());
        play_eagerly(game, tick);
        if game.view().is_some_and(|battle| !battle.report().stands_still) {
            break;
        }
    }
    places
}

#[test]
fn the_portraits_cross_the_screen_while_nothing_moves() {
    for disc in discs() {
        let library = library(&disc).map(eager);
        let game = library.and_then(|library| PlayedSession::played(library, UnitThreads::One));
        let mut game = game.unwrap_or_else(|error| panic!("{error:?}"));
        for (ally, count) in [(0, 1), (1, 2)] {
            game.open_battle(&request(ally)).expect("the battle of a mission");
            let places = shown_places(&mut game);
            let first = &places[0];
            assert_eq!(first.len(), count);
            assert_eq!(first[0], -448.0);
            assert!(first.get(1).is_none_or(|x| *x == 576.0));
            // They have left before the battle goes on.
            assert!(places.iter().any(|now| now.is_empty()));
            let last = places.iter().rfind(|now| !now.is_empty()).expect("a portrait");
            assert!(last[0] > 500.0 || last[0] < -400.0);
        }
    }
}

#[test]
fn nobody_crosses_the_screen_in_a_challenge() {
    for disc in discs() {
        let library = library(&disc).map(eager);
        let game = library.and_then(|library| PlayedSession::played(library, UnitThreads::One));
        let mut game = game.unwrap_or_else(|error| panic!("{error:?}"));
        game.open_with("battle_opening", CHALLENGE)
            .expect("a battle of the challenge");
        play_to_burst(&mut game);
        assert!(part(game.memory(), &["lead", "portraits"]).is_unit());
        assert!(game.voices().is_empty());
    }
}
