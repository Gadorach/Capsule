//! What others are told of a battle, then of what follows it.

use std::collections::BTreeMap;

use capsule_content::definition::PresenceDefinition;
use capsule_content::modification::ContentChoices;
use capsule_rehearsal::game::RehearsedGame as _;
use capsule_screen::input::ScreenButton;
use capsule_simulation::battle::UnitThreads;
use rhai::Map;

use super::played_session::PlayedSession;
use crate::input::ControlPorts;
use crate::presence::told_card;
use crate::tested_discs::{discs, library, library_with};

const BORG: &str = "pl0615";
/// Ticks until the battle is there, at most.
const LONGEST_OPENING: u32 = 1_000;
const REQUEST: &str = r#"#{
    mission: "mission_146", level: 0, time: 0, mode: "play", name: "",
    squad: [#{ number: 1, borg: "pl0615", colour: "normal", level: 0 }],
    ally: 0, ally_skill: 0, ally_squad: [],
}"#;
/// A mission where the player trains with two commanders.
const TRAINING: &str = r#"#{
    mission: "mission_057", level: 0, time: 0, mode: "play", name: "",
    squad: [#{ number: 1, borg: "pl0615", colour: "normal", level: 0 }],
    ally: 1, ally_skill: 4, ally_squad: ["pl0615"],
}"#;
/// The mod that tells Discord what the player does.
const MOD: &str = "discord_presence";
/// The mod whose screens tell which mode is played.
const MODES: &str = "modes";
const PRESENCE: &str = r#"
    application = "1"
    pictures = ["robot", "gear"]
    badge = { name = "robot" }
    elsewhere = { first = [{ en = "In the menus" }], pictures = [{ name = "robot" }] }

    [screens.campaign_battle]
    first = [{ en = "Campaign" }]
    second = [{ en = "Plays {borg}" }, { en = "Fights" }]
    pictures = [{ name = "arena_{stage}" }, { name = "gear", text = { en = "Campaign" } }]
    badge = { name = "gear" }
"#;

/// Goes on until the battle of a mission is there.
fn fight(game: &mut PlayedSession, request: &str) {
    game.open_battle(request).expect("the battle of a mission");
    let mut ports = ControlPorts::default();
    ports.plug(0).expect("a controller");
    let is_there = (0..LONGEST_OPENING).any(|_| {
        game.play(&ports).unwrap_or_else(|error| panic!("{error:?}"));
        game.view().is_some() && game.screen() == "campaign_battle"
    });
    assert!(is_there);
}

#[test]
fn the_borg_of_the_player_is_told_during_the_battle() {
    let presence: PresenceDefinition = toml::from_str(PRESENCE).expect("a valid definition");
    for disc in discs() {
        let game = library(&disc).and_then(|library| PlayedSession::played(library, UnitThreads::One));
        let mut game = game.unwrap_or_else(|error| panic!("{error:?}"));
        let line = |text: &str| Some(text.to_owned());
        let card = told_card(&presence, game.session_mut());
        assert_eq!(card.lines, [line("In the menus"), None]);
        assert_eq!(card.picture.map(|picture| picture.name), line("robot"));
        assert_eq!(card.badge, None);

        fight(&mut game, REQUEST);
        let library = game.library();
        let borg = &library.borgs[&BORG.parse().expect("a valid name")];
        let name = borg
            .name
            .in_languages(library.languages.iter().map(String::as_str));
        let second = name.map_or_else(|| "Fights".to_owned(), |name| format!("Plays {name}"));
        let card = told_card(&presence, game.session_mut());
        assert_eq!(card.lines, [line("Campaign"), Some(second)]);
        assert_eq!(card.picture.and_then(|picture| picture.text), line("Campaign"));
        assert_eq!(card.badge.map(|badge| badge.name), line("robot"));

        let stage = game.view().map(|battle| battle.cast().stage.to_string());
        let arena = format!("arena_{}", stage.expect("the stage of the battle"));
        let mut presence = presence.clone();
        presence.pictures.insert(arena.clone());
        let card = told_card(&presence, game.session_mut());
        assert_eq!(card.picture.map(|picture| picture.name), Some(arena));
        assert_eq!(card.badge.map(|badge| badge.name), line("gear"));
    }
}

#[test]
fn a_training_is_told_with_the_commanders_of_the_disc() {
    for disc in discs() {
        let choices = ContentChoices {
            modifications: BTreeMap::from([(MOD.parse().expect("a valid name"), true)]),
            ..ContentChoices::default()
        };
        let library = library_with(&disc, "mods", choices);
        let game = library.and_then(|library| PlayedSession::played(library, UnitThreads::One));
        let mut game = game.unwrap_or_else(|error| panic!("{error:?}"));
        fight(&mut game, TRAINING);
        let library = game.library();
        let names = ["commander_07", "commander_02"].map(|id| {
            let commander = &library.commanders[&id.parse().expect("a valid name")];
            let languages = library.languages.iter().map(String::as_str);
            commander.name.in_languages(languages).expect("a name").to_owned()
        });
        let stage = game.view().map(|battle| battle.cast().stage.to_string());
        let presence = library
            .presences
            .values()
            .next()
            .expect("the lines of the mod")
            .clone();
        let card = told_card(&presence, game.session_mut());
        assert_eq!(card.party, None);
        let [first, second] = card.lines.map(Option::unwrap_or_default);
        assert!(first.ends_with(&names.join(" & ")), "{first}");
        assert!(!first.contains('{') && !second.is_empty(), "{first} / {second}");
        let arena = stage.map(|stage| format!("arena_{stage}"));
        assert_eq!(card.picture.map(|picture| picture.name), arena);
        assert_eq!(card.badge.map(|badge| badge.name).as_deref(), Some("story"));
    }
}

#[test]
fn a_mode_is_told_with_where_the_player_is_in_it() {
    for disc in discs() {
        let modifications = [MOD, MODES].map(|name| (name.parse().expect("a valid name"), true));
        let choices = ContentChoices {
            modifications: BTreeMap::from(modifications),
            ..ContentChoices::default()
        };
        let library = library_with(&disc, "mods", choices);
        let game = library.and_then(|library| PlayedSession::watched(library, "mode_choice", 1));
        let mut game = game.unwrap_or_else(|error| panic!("{error:?}"));
        let presence = game.library().presences.values().next().cloned();
        let presence = presence.expect("the lines of the mod");
        let chosen = Map::from([("mode".into(), "mode_roguelike".into())]);
        game.open("mode_choice", chosen).expect("the list of the modes");
        let mut presses = (0..LONGEST_OPENING).map(|tick| {
            let mut ports = ControlPorts::default();
            let button = (tick % 2 == 0).then_some(ScreenButton::Confirm);
            ports.plug(0).expect("a controller").buttons.extend(button);
            ports
        });
        let is_there = presses.any(|ports| {
            game.play(&ports).unwrap_or_else(|error| panic!("{error:?}"));
            game.screen() == "mode_camp"
        });
        assert!(is_there);
        let [first, _] = told_card(&presence, game.session_mut())
            .lines
            .map(Option::unwrap_or_default);
        assert!(
            first.starts_with("Roguelike") || first.starts_with("ローグライク"),
            "{first}"
        );
        assert!(first.contains('1') && !first.contains('{'), "{first}");
    }
}
