//! What a mod brings to the campaign has names instead of the disc's numbers: a mission, its place, its words and its
//! people.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use capsule_content::definition::battle::{BattlePlan, CommanderPlan};
use capsule_content::definition::common::DefinitionId;
use capsule_content::modification::ContentChoices;
use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenRequest;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use rhai::{Array, Map};

use super::screen_run::{ScreenRun, saved_with, script_value, shelves, shelves_with};

/// The mod, which has given its name to the borg, to the one who leads it and to the mission too.
const MOD: &str = "g_blue";
const STAGE: &str = "bathroom";
const CAMPAIGN: &str = "campaign";
const FORCE_CHOICE: &str = "force_choice";
const VERSUS: &str = "campaign_versus";
const TITLE: &str = "title";
/// Ticks a screen takes to let the player act.
const READY: usize = 120;
/// Ticks between two buttons, and those the player goes on for, at most.
const BEAT: usize = 10;
const LONGEST: usize = 6000;
/// Ticks the screen before a battle lasts, at most.
const BEFORE_BATTLE: usize = 400;
/// A campaign kept without the mod, whose second mission is won, at the place of the new one.
const BEGUN: &str = r#"#{
    name: "AB",
    battles: 3,
    level: 0,
    is_begun: true,
    is_over: false,
    awaits_garage: false,
    energy: 1500,
    energy_limit: 1500,
    builds_force: true,
    place: 0,
    previous: 0,
    home: 0,
    open: [0],
    missions: #{
        mission_002: #{ is_open: true, is_done: true, wins: 1, losses: 0, tries: 0, opens_in: 0, closes_after: 0, ticks_open: 1, ticks_done: 1 },
    },
    owned: [
        #{ number: 1, borg: "pl0615", colour: "normal", level: 2, experience: 40, is_new: false },
        #{ number: 2, borg: "pl0001", colour: "normal", level: 0, experience: 0, is_new: false },
    ],
    next_number: 3,
    forces: [#{ name: "A", units: [2, 1] }],
    force: 0,
}"#;
const WON: &str = r#"#{
    mode: "after",
    mission: "g_blue",
    is_won: true,
    beside: [],
    against: ["g_blue"],
    fought: [2],
    hurt: [],
    defeated: [],
    seen: [#{ borg: "g_blue", colour: "normal" }],
}"#;

/// What is kept of a mission that was won once.
const WON_LONG_AGO: &str = "is_open: true, is_done: true, wins: 1, losses: 0, tries: 1, opens_in: 0, \
                            closes_after: 0, ticks_open: 1, ticks_done: 1";

static SHELVES: LazyLock<Vec<SceneShelf>> = LazyLock::new(|| {
    shelves_with(
        "server_mods",
        &ContentChoices {
            modifications: BTreeMap::from([(MOD.parse().expect("a valid name"), true)]),
            ..ContentChoices::default()
        },
    )
});

/// A folder with a mod that brings an ally.
const ALLIES: &str = "crates/capsule_screen/tests/real_disc/allies";
const ALLY: &str = "friend";
/// A folder with a mod that changes what the disc has.
const CHANGES: &str = "crates/capsule_screen/tests/real_disc/changes";
const CHANGED_ALLY: &str = "commander_01";
const NOTICE: &str = "notice";

fn open(shelf: &SceneShelf, screen: &str, saved: &SavedData, arguments: Map) -> ScreenRun {
    ScreenRun::open(shelf, screen, saved, arguments)
}

/// Goes on until the screen asks for something.
fn confirmed(run: &mut ScreenRun) -> ScreenRequest {
    for _ in 0..LONGEST / BEAT {
        if let Some(request) = run.request.take() {
            return request;
        }
        run.press(ScreenButton::Confirm);
        run.wait(BEAT);
    }
    panic!("the screen asks for nothing");
}

/// The arguments of the other screen the player goes to.
fn followed(run: &mut ScreenRun, expected: &str) -> Map {
    match confirmed(run) {
        ScreenRequest::Open { screen, arguments } => {
            assert_eq!(screen.as_str(), expected);
            arguments
        }
        other => panic!("another request: {other:?}"),
    }
}

#[test]
fn it_is_there_for_a_campaign_that_had_begun_without_it() {
    for shelf in SHELVES.iter() {
        let arguments = script_value(r#"#{ mode: "continue" }"#).cast();
        let mut run = open(shelf, CAMPAIGN, &saved_with(CAMPAIGN, BEGUN), arguments);
        let arguments = followed(&mut run, FORCE_CHOICE);
        assert_eq!(arguments["mission"].to_string(), MOD);

        let mut choice = open(shelf, FORCE_CHOICE, &run.saved, arguments);
        let battle = followed(&mut choice, VERSUS);
        let mut versus = open(shelf, VERSUS, &choice.saved, battle);
        versus.wait(BEFORE_BATTLE);
        let Some(ScreenRequest::Fight { plan, .. }) = versus.request else {
            panic!("no battle starts");
        };
        assert_eq!(plan.stage.as_str(), STAGE);
        let opponent = &plan.teams[1].commanders[0];
        assert_eq!(opponent.commander.as_ref().map(|id| id.as_str()), Some(MOD));
        assert_eq!(opponent.squad[0].borg.as_str(), MOD);
    }
}

#[test]
fn its_words_are_in_the_middle_of_their_bubble() {
    // The disc ends the last line too, and puts the words of a bubble of two lines there.
    let (lines, height) = (3, -124.0);
    for shelf in SHELVES.iter() {
        let arguments = script_value(r#"#{ mode: "continue" }"#).cast();
        let mut run = open(shelf, CAMPAIGN, &saved_with(CAMPAIGN, BEGUN), arguments);
        let is_said = (0..LONGEST / BEAT).any(|_| {
            run.press(ScreenButton::Confirm);
            run.wait(BEAT);
            run.shows_lines(lines, height)
        });
        assert!(is_said);
        assert!(run.request.is_none());
    }
}

/// The borgs at hand, by their names.
fn owned(run: &ScreenRun) -> Vec<String> {
    let campaign: Map = run.saved.get(CAMPAIGN).expect("a campaign is kept").cast();
    let owned: Array = campaign["owned"].clone().cast();
    let borgs = owned
        .into_iter()
        .map(|unit| unit.cast::<Map>()["borg"].to_string());
    borgs.collect()
}

/// The commanders who fight beside the player, by their names.
fn joined(run: &ScreenRun) -> Vec<String> {
    let campaign: Map = run.saved.get(CAMPAIGN).expect("a campaign is kept").cast();
    let joined: Array = campaign["joined"].clone().cast();
    joined.iter().map(ToString::to_string).collect()
}

#[test]
fn what_it_gave_waits_while_the_mod_is_off() {
    let gained = BEGUN
        .replace("pl0001", MOD)
        .replace("units: [2, 1]", "units: [2]");
    let mission = r#"#{ mode: "continue" }"#;
    for (with, without) in SHELVES.iter().zip(shelves()) {
        let mut run = open(
            without,
            CAMPAIGN,
            &saved_with(CAMPAIGN, &gained),
            script_value(mission).cast(),
        );
        run.wait(READY);
        run.press(ScreenButton::Extra);
        run.wait(READY);
        assert_eq!(owned(&run), ["pl0615"]);
        let mut run = open(with, CAMPAIGN, &run.saved, script_value(mission).cast());
        run.wait(READY);
        run.press(ScreenButton::Extra);
        run.wait(READY);
        let mut borgs = owned(&run);
        borgs.sort();
        assert_eq!(borgs, [MOD, "pl0615"]);
    }
}

/// The campaign where the player chooses among those who have joined for a mission of the disc.
fn begun_with(joined: &str) -> String {
    let joined = format!(r#"name: "AB", joined: {joined},"#);
    let begun = BEGUN.replace("name: \"AB\",", &joined);
    begun
        .replace("mission_002", "mission_005")
        .replace("is_done: true", "is_done: false")
        .replace("place: 0", "place: 8")
        .replace("open: [0]", "open: [0, 8]")
}

/// What the player asks for with the ally at that place, and the battle it starts.
fn battle_with(shelf: &SceneShelf, begun: &str, ally: usize) -> (Map, BattlePlan) {
    let arguments = script_value(r#"#{ mode: "back", mission: "mission_005", music: 5 }"#).cast();
    let mut run = open(shelf, CAMPAIGN, &saved_with(CAMPAIGN, begun), arguments);
    run.wait(READY);
    for _ in 0..ally {
        run.press(ScreenButton::Right);
        run.wait(READY);
    }
    let request = followed(&mut run, FORCE_CHOICE);
    let mut choice = open(shelf, FORCE_CHOICE, &run.saved, request.clone());
    let battle = followed(&mut choice, VERSUS);
    let mut versus = open(shelf, VERSUS, &choice.saved, battle);
    versus.wait(BEFORE_BATTLE);
    let Some(ScreenRequest::Fight { plan, .. }) = versus.request else {
        panic!("no battle starts");
    };
    (request, *plan)
}

fn name_of(commander: &CommanderPlan) -> Option<&str> {
    commander.commander.as_ref().map(DefinitionId::as_str)
}

#[test]
fn an_ally_of_a_mod_comes_after_those_of_the_disc() {
    let begun = begun_with(&format!(r#"["commander_01", "{ALLY}"]"#));
    for shelf in shelves_with(ALLIES, &ContentChoices::default()) {
        let (request, plan) = battle_with(&shelf, &begun, 1);
        assert_eq!(request["ally"].to_string(), ALLY);
        let squad: Array = request["ally_squad"].clone().cast();
        let squad: Vec<_> = squad.iter().map(ToString::to_string).collect();
        assert_eq!(squad, ["pl0000"]);
        assert_eq!(name_of(&plan.teams[0].commanders[1]), Some(ALLY));
    }
}

#[test]
fn a_mod_changes_a_mission_and_an_ally_of_the_disc() {
    let begun = begun_with(&format!(r#"["{CHANGED_ALLY}"]"#));
    let changed = CHANGED_ALLY.parse::<DefinitionId>().expect("a valid name");
    let borgs = |squad: &[DefinitionId]| squad.iter().map(ToString::to_string).collect::<Vec<_>>();
    for (shelf, own) in shelves_with(CHANGES, &ContentChoices::default())
        .iter()
        .zip(shelves())
    {
        let (_, plan) = battle_with(shelf, &begun, 0);
        let [opponent] = plan.teams[1].commanders.as_slice() else {
            panic!("the opponents of the disc are still there");
        };
        assert_eq!(name_of(opponent), Some("commander_04"));
        assert_eq!(opponent.squad[0].borg.as_str(), "pl0200");
        assert_eq!(name_of(&plan.teams[0].commanders[1]), Some(CHANGED_ALLY));

        let squads = &shelf.library().commanders[&changed].squads;
        let (added, kept) = squads.split_last().expect("the ally has forces");
        assert_eq!(borgs(added), ["pl0100", "pl0100"]);
        assert_eq!(kept, own.library().commanders[&changed].squads);
    }
}

#[test]
fn a_mod_puts_a_screen_in_the_menu_of_the_title() {
    for shelf in shelves_with(CHANGES, &ContentChoices::default()) {
        let mut title = open(&shelf, TITLE, &SavedData::default(), Map::new());
        title.wait(READY);
        let arguments = followed(&mut title, NOTICE);
        let mut notice = open(&shelf, NOTICE, &title.saved, arguments);
        // The name of a borg in its own colour, then that of the player in the usual one.
        assert_eq!(notice.letter_colours(), [21, 21, 21, 21, 20, 20]);
        followed(&mut notice, TITLE);
    }
}

#[test]
fn it_gives_its_borg_to_who_wins_it() {
    for shelf in SHELVES.iter() {
        let arguments = script_value(WON).cast();
        let mut run = open(shelf, CAMPAIGN, &saved_with(CAMPAIGN, BEGUN), arguments);
        let ScreenRequest::Visit { screen, arguments } = confirmed(&mut run) else {
            panic!("nothing is given");
        };
        let mut visited = open(shelf, screen.as_str(), &run.saved, arguments);
        assert!(matches!(confirmed(&mut visited), ScreenRequest::Close));

        run.wait(READY);
        run.press(ScreenButton::Extra);
        run.wait(READY);
        assert!(owned(&run).iter().any(|borg| borg == MOD));
        assert_eq!(joined(&run), ["commander_01", MOD]);
    }
}

#[test]
fn it_fights_beside_who_had_won_its_mission_before_it_could() {
    let won = format!("missions: #{{ {MOD}: #{{ {WON_LONG_AGO} }},");
    let begun = begun_with(r#"["commander_01"]"#).replace("missions: #{", &won);
    for shelf in SHELVES.iter() {
        let (request, plan) = battle_with(shelf, &begun, 1);
        assert_eq!(request["ally"].to_string(), MOD);
        assert_eq!(name_of(&plan.teams[0].commanders[1]), Some(MOD));
        assert_eq!(plan.teams[0].commanders[1].squad[0].borg.as_str(), MOD);
    }
}
