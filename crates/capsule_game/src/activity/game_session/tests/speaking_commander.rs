//! What a commander that a mod brings says in a battle, with a face the disc has, and what is said once it is over.

use std::collections::BTreeMap;
use std::path::Path;

use capsule_content::definition::audio::SoundName;
use capsule_content::modification::ContentChoices;
use capsule_rehearsal::game::RehearsedGame as _;
use capsule_rehearsal::game::memory::{list, number, word};
use capsule_simulation::battle::UnitThreads;

use super::played_session::PlayedSession;
use crate::battle::PLAYER_TEAM;
use crate::input::ControlPorts;
use crate::tested_discs::{discs, library_with};

/// The mod, which has given its name to the mission and to the one who speaks too.
const MOD: &str = "g_blue";
/// Ticks until the words are over, at most.
const LONGEST_OPENING: u32 = 1_500;
/// Ticks a player who does nothing resists, at most, and those the results are shown for.
const LONGEST_BATTLE: u32 = 30_000;
const RESULTS: u32 = 600;
const REQUEST: &str = r#"#{
    mission: "g_blue", level: 0, time: 0, mode: "play", name: "",
    squad: [#{ number: 1, borg: "pl0615", colour: "normal", level: 0 }],
    ally: 0, ally_skill: 0, ally_squad: [],
}"#;

/// The battle of the mission, and the controller of the player.
fn battle(disc: &Path) -> (PlayedSession, ControlPorts) {
    let choices = ContentChoices {
        modifications: BTreeMap::from([(MOD.parse().expect("a valid name"), true)]),
        ..ContentChoices::default()
    };
    let library = library_with(disc, "server_mods", choices);
    let game = library.and_then(|library| PlayedSession::played(library, UnitThreads::One));
    let mut game = game.unwrap_or_else(|error| panic!("{error:?}"));
    game.open_battle(REQUEST).expect("the battle of a mission");
    let mut ports = ControlPorts::default();
    ports.plug(0).expect("a controller");
    (game, ports)
}

#[test]
fn the_results_are_shown_with_the_voice_of_a_mod() {
    for disc in discs() {
        let (mut game, ports) = battle(&disc);
        let mut results = 0;
        for _ in 0..LONGEST_BATTLE {
            game.play(&ports).unwrap_or_else(|error| panic!("{error:?}"));
            results += u32::from(word(game.memory(), &["lead", "state"]) == "results");
            if results > RESULTS {
                break;
            }
        }
        assert!(results > RESULTS, "{results} ticks of results");
    }
}

#[test]
fn a_commander_of_a_mod_shows_its_face_while_it_speaks() {
    for disc in discs() {
        let (mut game, ports) = battle(&disc);
        let mut spoken = 0;
        let mut seen = 0;
        for _ in 0..LONGEST_OPENING {
            game.play(&ports).unwrap_or_else(|error| panic!("{error:?}"));
            let Some(battle) = game.view() else {
                continue;
            };
            let teams: Vec<_> = battle.report().units.iter().map(|unit| unit.team).collect();
            let own = SoundName::Named(MOD.to_owned());
            spoken += u32::from(game.voices().iter().any(|voice| voice.speaker == own));
            for face in list(game.memory(), &["lead", "faces", "faces"]) {
                let speaker = usize::try_from(number(&face, &["unit"])).expect("a unit");
                assert_ne!(teams[speaker], PLAYER_TEAM);
                seen += 1;
            }
        }
        assert!(
            spoken > 0 && seen > 0,
            "{spoken} ticks of words, {seen} with a face"
        );
    }
}
