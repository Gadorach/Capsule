//! The borg that a mod in memory gives, while it is there and once it is not there any more.

use std::sync::{Arc, LazyLock};

use capsule_content::definition::battle::BattlePlan;
use capsule_content::modification::{CarriedModification, CarriedReach};
use capsule_screen::input::ScreenButton;
use capsule_screen::player::{ScreenOpening, ScreenRequest};
use capsule_screen::saved::{SavedData, SavedSlots};
use capsule_screen::shelf::SceneShelf;
use rhai::{Array, Dynamic, INT, Map};

use super::garage::{Garage, READY, list, units};
use super::local_players::LocalPlayers;
use super::screen_run::{ScreenRun, saved_with, shelves, shelves_carrying};

const FILES: [(&str, &str); 3] = [
    ("mod.toml", "id = 'prize'\nname = 'Prize'\nversion = '1.0'"),
    (
        "content/borgs/prize_borg.toml",
        "based_on = 'pl0615'\nname = { en = 'PRIZE' }\nname_pictures = { remove = true }\n[icon.scene]\ndye = 'prize_dye'",
    ),
    (
        "content/dyes/prize_dye.toml",
        "[[changes]]\nhues = [325.0, 25.0]\nturn = 90.0",
    ),
];
const PRIZE: &str = "prize_borg";
const CAMPAIGN: &str = "campaign";
const TITLE: &str = "title";
const GARAGE: &str = "garage";
/// Places of the box.
const BOX: usize = 200;
/// Ticks each page of the versus takes to let the players choose.
const VERSUS_PAGE: usize = 120;
/// A player who has had the prize for some time: it leads the first force, it is alone in the third one, and the second
/// one does without it.
const OWNER: &str = r#"#{
    name: "A",
    owned: [
        #{ number: 1, borg: "pl0000", colour: "normal", level: 2, experience: 40, is_new: false, place: 0 },
        #{ number: 2, borg: "prize_borg", colour: "gold", level: 4, experience: 170, is_new: false, place: 7 },
        #{ number: 3, borg: "pl0200", colour: "normal", level: 0, experience: 0, is_new: false, place: 1 },
    ],
    stored: [],
    crystals: [],
    next_number: 4,
    prizes: ["prize_borg"],
    forces: [
        #{ name: "A", units: [3, 2, 1] },
        #{ name: "B", units: [1, 3] },
        #{ name: "C", units: [2] },
    ],
    force: 0,
}"#;

static CARRYING: LazyLock<Vec<SceneShelf>> = LazyLock::new(|| {
    let files = FILES.map(|(path, content)| (path.to_owned(), content.as_bytes().to_owned()));
    let prize = CarriedModification::new(files.into(), CarriedReach::Additions).expect("a valid mod");
    shelves_carrying(&Arc::new(prize))
});

/// Opens a screen as the program does, with the borgs that the content gives.
fn open(shelf: &SceneShelf, screen: &str, saved: impl Into<SavedSlots>) -> ScreenRun {
    let mut run = ScreenRun::begin(
        shelf,
        ScreenOpening {
            saved: saved.into(),
            prizes: shelf.library().added_borgs().cloned().collect(),
            ..ScreenOpening::new(screen.parse().expect("a valid name"), 1)
        },
    );
    run.wait(READY);
    run
}

fn kept(saved: &SavedData) -> Map {
    saved.get(CAMPAIGN).expect("a campaign is kept").cast()
}

/// What the garage shows of a save, then keeps.
fn visit(shelf: &SceneShelf, saved: &SavedData) -> Map {
    let run = open(shelf, GARAGE, saved.clone());
    Garage { run }.leave().0
}

fn count(kept: &Map, kind: &str) -> usize {
    let things = list(kept, kind);
    things
        .iter()
        .filter(|thing| thing["borg"].to_string() == PRIZE)
        .count()
}

fn prize_of(kept: &Map) -> Map {
    let mut owned = list(kept, "owned").into_iter();
    owned
        .find(|unit| unit["borg"].to_string() == PRIZE)
        .expect("the player has the borg")
}

/// The numbers of the first forces.
fn forces(kept: &Map) -> Vec<Vec<INT>> {
    list(kept, "forces").iter().take(3).map(units).collect()
}

/// A player with a box, and maybe a warehouse, full of the same borg.
fn full(stored: usize) -> SavedData {
    let units = |count: usize, first: usize| -> Dynamic {
        let units = (0..count).map(|place| {
            let unit = Map::from_iter([
                (
                    "number".into(),
                    INT::try_from(first + place).expect("a small number").into(),
                ),
                ("borg".into(), "pl0000".into()),
                ("colour".into(), "normal".into()),
                ("level".into(), INT::from(0).into()),
                ("experience".into(), INT::from(0).into()),
                ("is_new".into(), false.into()),
                (
                    "place".into(),
                    INT::try_from(place).expect("a small number").into(),
                ),
            ]);
            Dynamic::from(unit)
        });
        units.collect::<Array>().into()
    };
    let saved = saved_with(CAMPAIGN, OWNER);
    let mut campaign = kept(&saved);
    campaign.insert("owned".into(), units(BOX, 1));
    campaign.insert("stored".into(), units(stored, BOX + 1));
    campaign.insert(
        "next_number".into(),
        INT::try_from(BOX + stored + 1).expect("a small number").into(),
    );
    campaign.insert("prizes".into(), Array::new().into());
    // The garage is not left without any force.
    let force = Map::from_iter([
        ("name".into(), "A".into()),
        ("units".into(), vec![Dynamic::from(INT::from(1))].into()),
    ]);
    campaign.insert("forces".into(), vec![Dynamic::from(force)].into());
    saved.set(CAMPAIGN.to_owned(), campaign.into());
    saved
}

#[test]
fn the_title_gives_the_borg_once() {
    for shelf in CARRYING.iter() {
        // A player who has not begun has the usual first borg too.
        let saved = open(shelf, TITLE, SavedData::default()).saved;
        assert_eq!(count(&kept(&saved), "owned"), 1);
        assert!(list(&kept(&saved), "owned").len() > 1);
        assert_eq!(kept(&saved)["is_begun"].as_bool(), Ok(false));

        let saved = open(shelf, TITLE, saved).saved;
        assert_eq!(count(&kept(&saved), "owned"), 1);
        assert_eq!(count(&visit(shelf, &saved), "owned"), 1);

        // What is lost in any way is not given again.
        let mut campaign = kept(&saved);
        let others = list(&campaign, "owned")
            .into_iter()
            .filter(|unit| unit["borg"].to_string() != PRIZE);
        let others: Array = others.map(Dynamic::from).collect();
        campaign.insert("owned".into(), others.into());
        saved.set(CAMPAIGN.to_owned(), campaign.into());
        assert_eq!(count(&visit(shelf, &saved), "owned"), 0);
    }
}

#[test]
fn nothing_is_kept_when_there_is_nothing_to_give() {
    for shelf in shelves() {
        let run = open(shelf, TITLE, SavedData::default());
        assert!(run.saved.get(CAMPAIGN).is_none());
    }
}

#[test]
fn the_borg_goes_where_there_is_room() {
    for shelf in CARRYING.iter() {
        let capacity = |list: &str| {
            let stock = &shelf.library().free_tables[&"stock".parse().expect("a valid name")].values;
            usize::try_from(stock[list].as_integer().expect("a number")).expect("a small number")
        };
        assert_eq!(capacity("box"), BOX);
        let put_away = open(shelf, TITLE, full(0)).saved;
        let put_away = kept(&put_away);
        assert_eq!([count(&put_away, "owned"), count(&put_away, "stored")], [0, 1]);

        // It waits for the player to make some room.
        let everything = full(capacity("warehouse"));
        let saved = open(shelf, TITLE, everything).saved;
        let mut campaign = visit(shelf, &saved);
        assert_eq!([count(&campaign, "owned"), count(&campaign, "stored")], [0, 0]);
        let mut stored = list(&campaign, "stored");
        stored.pop();
        let stored: Array = stored.into_iter().map(Dynamic::from).collect();
        campaign.insert("stored".into(), stored.into());
        saved.set(CAMPAIGN.to_owned(), campaign.into());
        assert_eq!(count(&visit(shelf, &saved), "stored"), 1);
    }
}

#[test]
fn the_borg_leaves_with_its_content_and_finds_its_place_again() {
    for (alone, carrying) in shelves().iter().zip(CARRYING.iter()) {
        let saved = saved_with(CAMPAIGN, OWNER);
        let before = visit(carrying, &saved);
        assert_eq!(forces(&before), [vec![3, 2, 1], vec![1, 3], vec![2]]);

        // The name of a borg written in a save by hand gives nothing either.
        let without = visit(alone, &saved);
        assert_eq!([count(&without, "owned"), count(&without, "stored")], [0, 0]);
        assert_eq!(forces(&without), [vec![3, 1], vec![1, 3], vec![]]);
        assert_eq!(list(&without, "owned").len(), 2);

        // The same again: nothing is lost by going on without it.
        let saved = saved_with_campaign(without);
        let without = visit(alone, &saved);
        assert_eq!(count(&without, "owned"), 0);

        let after = visit(carrying, &saved_with_campaign(without));
        assert_eq!(forces(&after), [vec![3, 2, 1], vec![1, 3], vec![2]]);
        assert_eq!(list(&after, "forces")[2]["name"].to_string(), "C");
        let (before, after) = (prize_of(&before), prize_of(&after));
        for name in ["number", "colour", "level", "experience", "place"] {
            assert_eq!(before[name].to_string(), after[name].to_string(), "{name}");
        }
        assert!(!after.contains_key("ranks"));
    }
}

fn saved_with_campaign(campaign: Map) -> SavedData {
    let saved = SavedData::default();
    saved.set(CAMPAIGN.to_owned(), campaign.into());
    saved
}

#[test]
fn the_force_that_fights_has_somebody_until_the_borg_is_back() {
    let owner = OWNER.replace("force: 0,", "force: 2,");
    for (alone, carrying) in shelves().iter().zip(CARRYING.iter()) {
        let without = visit(alone, &saved_with(CAMPAIGN, &owner));
        assert_eq!(forces(&without)[2], [1]);
        let after = visit(carrying, &saved_with_campaign(without));
        assert_eq!(forces(&after)[2], [2]);
    }
}

#[test]
fn the_borg_is_neither_thrown_away_nor_given() {
    // It is in the first place of the box, and in no force.
    let owner = OWNER
        .replace("place: 0 }", "place: 8 }")
        .replace("place: 7 }", "place: 0 }");
    let owner = owner
        .replace("[3, 2, 1]", "[3, 1]")
        .replace("units: [2]", "units: []");
    for shelf in CARRYING.iter() {
        let usual = owner.replace("borg: \"prize_borg\"", "borg: \"pl0001\"");
        for (file, left) in [(&owner, 3), (&usual, 2)] {
            let mut garage = Garage {
                run: open(shelf, GARAGE, saved_with(CAMPAIGN, file)),
            };
            garage.press(ScreenButton::Other);
            garage.choose(5);
            garage.run.press(ScreenButton::Up);
            garage.press(ScreenButton::Confirm);
            garage.press(ScreenButton::Cancel);
            garage.press(ScreenButton::Cancel);
            // The menu goes over the line that is closed, and the borg may be put away instead.
            let kept = garage.leave().0;
            assert_eq!(list(&kept, "owned").len() + list(&kept, "stored").len(), left);
        }

        let run = open(
            shelf,
            "trade",
            SavedSlots {
                player: saved_with(CAMPAIGN, &owner).into(),
                guest: saved_with(CAMPAIGN, &OWNER.replace("prize_borg", "pl0001")),
                ..SavedSlots::default()
            },
        );
        let mut players = LocalPlayers::open(run, 2, READY);
        for player in 0..2 {
            players.press(&[player], ScreenButton::Confirm, READY);
        }
        // Every borg of the player is in a force or stays.
        for _ in 0..3 {
            players.press(&[0], ScreenButton::Confirm, 1);
            players.press(&[0], ScreenButton::Down, 1);
        }
        let memory = players.run.memory().clone().cast::<Map>();
        let side = memory["sides"].clone().cast::<Array>().remove(0).cast::<Map>();
        let picks: Array = side["picks"].clone().cast();
        assert!(picks.iter().all(Dynamic::is_unit), "{picks:?}");
    }
}

#[test]
fn the_borg_has_its_sheet_and_its_place_in_every_order() {
    for shelf in CARRYING.iter() {
        let mut garage = Garage {
            run: open(shelf, GARAGE, saved_with(CAMPAIGN, OWNER)),
        };
        garage.press(ScreenButton::Other);
        garage.choose(0);
        for order in 0..6 {
            garage.press(ScreenButton::Other);
            garage.choose(order);
            garage.press(ScreenButton::Cancel);
        }
        let arguments = Map::from_iter([
            (
                "thing".into(),
                prize_of(&kept(&saved_with(CAMPAIGN, OWNER))).into(),
            ),
            ("is_crystal".into(), false.into()),
            ("is_owner".into(), true.into()),
        ]);
        let mut sheet = ScreenRun::open(shelf, "borg_sheet", &SavedData::default(), arguments);
        sheet.wait(READY);
        sheet.press(ScreenButton::Right);
        sheet.press(ScreenButton::Cancel);
        sheet.wait(READY);
        assert!(matches!(sheet.request, Some(ScreenRequest::Close)));
    }
}

/// The battle of a player alone who keeps every choice, with the first force of a file.
fn versus(shelf: &SceneShelf) -> BattlePlan {
    let mut versus = LocalPlayers::open(open(shelf, "versus", saved_with(CAMPAIGN, OWNER)), 1, READY);
    versus.press(&[0], ScreenButton::Confirm, VERSUS_PAGE);
    versus.press(&[0], ScreenButton::Start, VERSUS_PAGE);
    versus.press(&[0], ScreenButton::Confirm, VERSUS_PAGE);
    for _ in 0..5 {
        versus.press(&[0], ScreenButton::Start, VERSUS_PAGE);
    }
    versus.fight(shelf, "battle_opening").0
}

#[test]
fn the_borg_fights_in_the_versus_while_it_is_there() {
    let squad = |shelf: &SceneShelf| -> Vec<String> {
        let plan = versus(shelf);
        let squad = plan.teams[0].commanders[0].squad.iter();
        squad.map(|unit| unit.borg.to_string()).collect()
    };
    for (alone, carrying) in shelves().iter().zip(CARRYING.iter()) {
        assert_eq!(squad(alone), ["pl0200", "pl0000"]);
        assert_eq!(squad(carrying), ["pl0200", PRIZE, "pl0000"]);
    }
}

#[test]
fn the_campaign_of_a_mode_starts_without_it() {
    for shelf in CARRYING.iter() {
        let saved = SavedSlots::from(SavedData::default());
        let parts = saved.player.clone();
        parts.replace_part(CAMPAIGN.to_owned(), "mode_hardcore".to_owned());
        let run = open(shelf, GARAGE, saved);
        let kept = run.memory().clone().cast::<Map>()["kept"].clone().cast::<Map>();
        assert_eq!(count(&kept, "owned"), 0);
    }
}
