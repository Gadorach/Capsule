//! What the campaign shares with the garage: the forces, the borgs and what the player knows.

use capsule_content::definition::audio::SoundName;
use capsule_screen::board::SoundOrder;
use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenRequest;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use rhai::{Array, INT, Map};

use super::screen_run::{ScreenRun, saved_with, script_value, shelves};

const CAMPAIGN: &str = "campaign";
const FORCE_CHOICE: &str = "force_choice";
const VERSUS: &str = "campaign_versus";
const REWARDS: &str = "campaign_rewards";
const GARAGE: &str = "garage";
const RECORDS: &str = "campaign_records";
const OPENING: &str = "opening";
/// Ticks a screen takes to let the player act, and to go away.
const READY: usize = 120;
/// Ticks the screen before a battle lasts, at most.
const BEFORE_BATTLE: usize = 400;
/// Ticks the player goes on for, at most, to see every reward.
const REWARDS_LIMIT: usize = 6000;
/// Ticks the end of a campaign lasts at most, without the player.
const FAREWELL_LIMIT: usize = 1500;
const ENERGY: INT = 1500;
/// Borgs the player can have at hand.
const BOX: usize = 200;
/// A campaign that has begun, with an open mission where the player is and a force of two borgs, one of which leads.
const BEGUN: &str = r#"#{
    name: "AB",
    battles: 3,
    level: 0,
    is_begun: true,
    is_over: false,
    energy: 1500,
    energy_limit: 1500,
    builds_force: true,
    place: 9,
    previous: 9,
    home: 9,
    open: [0, 9],
    missions: #{
        mission_146: #{ is_open: true, is_done: false, wins: 0, losses: 0, tries: 0, opens_in: 0, closes_after: 0, ticks_open: 0, ticks_done: 0 },
    },
    owned: [
        #{ number: 1, borg: "pl0615", colour: "normal", level: 2, experience: 40, is_new: false },
        #{ number: 2, borg: "pl0001", colour: "normal", level: 0, experience: 0, is_new: false },
    ],
    next_number: 3,
    forces: [#{ name: "A", units: [2, 1] }],
    force: 0,
}"#;
/// What is heard before a battle.
const MUSIC: INT = 5;
const TO_MISSION: &str = r#"#{ mode: "back", mission: "mission_146", music: 5 }"#;
/// What a campaign that is over tells of itself.
const RECORDED: &str = r#"#{
    level: 2,
    clears: 2,
    is_over: false,
    companions: ["commander_01"],
    joined: ["commander_01", "commander_05"],
    records: #{
        ticks: 500000,
        borgs: 3,
        parts: 12,
        won: #{ "1": 2, "7": 1 },
        lost: #{ "7": 1 },
        beside: #{ "5": 1 },
        battles: #{ won: 3, lost: 1 },
    },
}"#;
/// A battle that is won after defeats enough for a reward.
const WON: &str = r#"#{
    mode: "after",
    mission: "mission_146",
    is_won: true,
    beside: [],
    against: [1],
    fought: [2],
    hurt: [], defeated: [#{ borg: "pl0204", colour: "normal", count: 200 }, #{ borg: "pl0001", colour: "normal", count: 200 }],
    seen: [#{ borg: "pl0204", colour: "normal" }, #{ borg: "pl0200", colour: "gold" }],
}"#;

fn campaign(shelf: &SceneShelf, saved: &SavedData, arguments: &str) -> ScreenRun {
    ScreenRun::open(shelf, CAMPAIGN, saved, script_value(arguments).cast())
}

/// The arguments of the other screen that opens.
fn opened(run: &mut ScreenRun, expected: &str) -> Map {
    match run.request.take() {
        Some(ScreenRequest::Open { screen, arguments }) => {
            assert_eq!(screen.as_str(), expected);
            arguments
        }
        other => panic!("no screen opens: {other:?}"),
    }
}

fn numbers(units: &Map, name: &str) -> Vec<INT> {
    let units: Array = units[name].clone().cast();
    units
        .into_iter()
        .map(|unit| unit.cast::<Map>()["number"].as_int().expect("a number"))
        .collect()
}

fn kept(run: &ScreenRun) -> Map {
    run.saved.get(CAMPAIGN).expect("a campaign is kept").cast()
}

#[test]
fn the_shadow_only_covers_the_places_the_story_gives_it() {
    let covered = BEGUN.replace("energy: 1500,", r#"energy: 1500, looks: #{ "9": 6 },"#);
    for shelf in shelves() {
        // A place has a part that hides the rest and a part that is seen through.
        for (begun, parts) in [(BEGUN, 0), (&covered, 2)] {
            let mut run = campaign(shelf, &saved_with(CAMPAIGN, begun), TO_MISSION);
            run.wait(READY);
            assert_eq!(run.early_pieces(), parts);
        }
    }
}

#[test]
fn a_mission_is_fought_with_the_force_of_the_garage() {
    for shelf in shelves() {
        let mut run = campaign(shelf, &saved_with(CAMPAIGN, BEGUN), TO_MISSION);
        run.wait(READY);
        run.press(ScreenButton::Confirm);
        run.wait(READY);
        let arguments = opened(&mut run, FORCE_CHOICE);
        assert_eq!(arguments["energy"].as_int(), Ok(ENERGY));

        let mut choice = ScreenRun::open(shelf, FORCE_CHOICE, &run.saved, arguments);
        choice.wait(READY);
        choice.press(ScreenButton::Confirm);
        choice.wait(READY);
        let battle = opened(&mut choice, VERSUS);
        assert_eq!(numbers(&battle, "squad"), [2, 1]);

        let mut versus = ScreenRun::open(shelf, VERSUS, &choice.saved, battle);
        versus.wait(BEFORE_BATTLE);
        assert!(matches!(versus.request, Some(ScreenRequest::Fight { .. })));
    }
}

#[test]
fn a_player_chooses_among_those_who_have_joined() {
    for shelf in shelves() {
        let joined = r#"joined: ["commander_01", "commander_02"], squads: #{ commander_02: 3 }, name: "AB","#;
        // The mission is not at the same place.
        let begun = BEGUN.replace("name: \"AB\",", joined);
        let begun = begun
            .replace("mission_146", "mission_005")
            .replace("9,", "8,")
            .replace(", 9", ", 8");
        let saved = saved_with(CAMPAIGN, &begun);
        let mut run = campaign(
            shelf,
            &saved,
            r#"#{ mode: "back", mission: "mission_005", music: 5 }"#,
        );
        run.wait(READY);
        run.press(ScreenButton::Right);
        run.wait(READY);
        run.press(ScreenButton::Confirm);
        run.wait(READY);
        let arguments = opened(&mut run, FORCE_CHOICE);
        assert_eq!(arguments["ally"].as_int(), Ok(2));
        let second = &shelf.library().commanders[&"commander_02".parse().expect("a valid name")];
        let borgs: Array = arguments["ally_squad"].clone().cast();
        let borgs: Vec<_> = borgs.iter().map(ToString::to_string).collect();
        let squad: Vec<_> = second.squads[3].iter().map(ToString::to_string).collect();
        assert_eq!(borgs, squad);
    }
}

#[test]
fn a_player_who_makes_no_force_fights_alone() {
    for shelf in shelves() {
        let without_force = BEGUN.replace("builds_force: true", "builds_force: false");
        let saved = saved_with(CAMPAIGN, &without_force);
        let mut run = campaign(shelf, &saved, TO_MISSION);
        run.wait(READY);
        run.press(ScreenButton::Confirm);
        run.wait(READY);
        let battle = opened(&mut run, VERSUS);
        assert_eq!(numbers(&battle, "squad"), [1]);
    }
}

#[test]
fn a_battle_that_is_won_fills_the_garage_and_the_collection() {
    for shelf in shelves() {
        let mut run = campaign(shelf, &saved_with(CAMPAIGN, BEGUN), WON);
        run.wait(2);
        let Some(ScreenRequest::Visit { screen, arguments }) = run.request.take() else {
            panic!("no reward is shown");
        };
        assert_eq!(screen.as_str(), REWARDS);
        let mut rewards = ScreenRun::open(shelf, REWARDS, &run.saved, arguments);
        for _ in 0..REWARDS_LIMIT {
            if rewards.request.is_some() {
                break;
            }
            rewards.press(ScreenButton::Start);
            rewards.press(ScreenButton::Confirm);
        }
        assert!(matches!(rewards.request, Some(ScreenRequest::Close)));

        run.wait(READY);
        run.press(ScreenButton::Extra);
        run.wait(READY);
        let arguments = opened(&mut run, GARAGE);
        assert_eq!(arguments["limit"].as_int(), Ok(ENERGY));
        let kept = kept(&run);
        let gained = numbers(&kept, "owned").len() + numbers(&kept, "crystals").len();
        assert!(gained > 2);
        let known: Map = kept["known"].clone().cast();
        let seen: Map = known["seen"].clone().cast();
        assert!(seen.len() > 2);

        let records: Map = kept["records"].clone().cast();
        assert!(records["borgs"].as_int().unwrap() + records["parts"].as_int().unwrap() > 0);
        assert!(records["ticks"].as_int().unwrap() > 0);
        assert_eq!(recorded(&records, "battles", "won"), 1);
        assert_eq!(recorded(&records, "won", "1"), 1);
    }
}

/// How many times something is counted in the records of a campaign.
fn recorded(records: &Map, kind: &str, name: &str) -> INT {
    let counts: Map = records[kind].clone().cast();
    counts[name].as_int().expect("a count")
}

#[test]
fn a_battle_that_is_lost_gives_nothing_and_goes_back_to_the_map() {
    for shelf in shelves() {
        let lost = WON.replace("is_won: true", "is_won: false");
        let lost = format!("{lost} + #{{ defeated: [] }}");
        let mut run = campaign(shelf, &saved_with(CAMPAIGN, BEGUN), &lost);
        run.wait(READY);
        assert!(run.request.is_none());
        run.press(ScreenButton::Extra);
        run.wait(READY);
        opened(&mut run, GARAGE);
        let kept = kept(&run);
        assert_eq!(kept["losses"].as_int(), Ok(1));
        assert_eq!(numbers(&kept, "owned"), [1, 2]);
        let missions: Map = kept["missions"].clone().cast();
        let mission: Map = missions["mission_146"].clone().cast();
        assert_eq!(mission["is_done"].as_bool(), Ok(false));
        assert_eq!(mission["losses"].as_int(), Ok(1));
        let records: Map = kept["records"].clone().cast();
        assert_eq!(recorded(&records, "battles", "lost"), 1);
        assert_eq!(recorded(&records, "lost", "1"), 1);

        run.press(ScreenButton::Extra);
        run.wait(READY);
        opened(&mut run, GARAGE);
    }
}

#[test]
fn what_was_heard_before_a_battle_is_heard_again_after_it() {
    for shelf in shelves() {
        let lost = WON.replace("is_won: true", "is_won: false");
        let lost = format!("{lost} + #{{ defeated: [], music: {MUSIC} }}");
        let mut run = campaign(shelf, &saved_with(CAMPAIGN, BEGUN), &lost);
        run.wait(READY);
        let mut musics = run.take_sounds().into_iter().filter_map(|order| match order {
            SoundOrder::Music(music) => Some(music),
            _ => None,
        });
        assert_eq!(musics.next(), Some(SoundName::Number(MUSIC)));
    }
}

#[test]
fn the_end_of_a_campaign_is_told_then_kept_and_the_game_opens_again() {
    for shelf in shelves() {
        let mut run = ScreenRun::open(shelf, RECORDS, &saved_with(CAMPAIGN, RECORDED), Map::new());
        run.wait(READY);
        assert!(run.request.is_none());
        // The sums, the commanders, back to the sums, then on to the last picture.
        for button in [
            ScreenButton::Confirm,
            ScreenButton::Down,
            ScreenButton::Cancel,
            ScreenButton::Start,
            ScreenButton::Confirm,
        ] {
            run.press(button);
            run.wait(READY);
            assert!(run.request.is_none());
            assert_eq!(kept(&run)["is_over"].as_bool(), Ok(false));
        }
        run.wait(FAREWELL_LIMIT);
        opened(&mut run, OPENING);
        let kept = kept(&run);
        assert_eq!(kept["is_over"].as_bool(), Ok(true));
        assert_eq!(kept["level"].as_int(), Ok(3));
        assert_eq!(kept["clears"].as_int(), Ok(3));
        let companions: Array = kept["companions"].clone().cast();
        assert_eq!(companions.len(), 2);
    }
}

#[test]
fn what_is_gained_with_a_full_box_goes_to_the_warehouse() {
    for shelf in shelves() {
        let owned: Vec<String> = (1..=BOX)
            .map(|number| format!(r#"#{{ number: {number}, borg: "pl0000", colour: "normal", level: 0, experience: 0, is_new: false }}"#))
            .collect();
        let full = format!(
            r#"{} + #{{ owned: [{}], next_number: {} }}"#,
            BEGUN,
            owned.join(","),
            BOX + 1
        );
        let mut run = campaign(shelf, &saved_with(CAMPAIGN, &full), WON);
        run.wait(READY);
        run.press(ScreenButton::Extra);
        run.wait(READY);
        opened(&mut run, GARAGE);
        let kept = kept(&run);
        assert_eq!(numbers(&kept, "owned").len(), BOX);
        assert!(!numbers(&kept, "stored").is_empty());
    }
}
