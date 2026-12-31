use capsule_content::definition::campaign::MissionDefinition;
use capsule_content::library::ContentLibrary;
use capsule_screen::saved::SavedData;
use rhai::{Array, Dynamic, INT, Map};

/// Part of what the player keeps that the campaign has.
const CAMPAIGN: &str = "campaign";
/// The borg every player starts with, and its colour.
const FIRST_BORG: (&str, &str) = ("pl0615", "normal");
/// What tells the first borg from the others.
const FIRST_NUMBER: INT = 1;
/// A count of what has not started.
const NOTHING: INT = 0;
const PLAYER_NAME: &str = "AB";

/// A mission of the campaign, alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissionStart {
    /// Identifier of the mission.
    pub mission: String,
    /// The first level of difficulty that has the mission.
    pub level: INT,
    place: INT,
    ally: INT,
    ally_skill: INT,
    /// Borgs of the ally, when the mission chooses them.
    ally_squad: Vec<String>,
}

impl MissionStart {
    /// Every mission that something opens during the campaign.
    #[must_use]
    pub fn every(library: &ContentLibrary) -> Vec<Self> {
        let missions = library.missions.iter();
        let opened = missions.filter(|(_, mission)| !mission.unlock.is_empty());
        opened
            .map(|(id, mission)| Self::new(id.to_string(), mission))
            .collect()
    }

    fn new(id: String, mission: &MissionDefinition) -> Self {
        let number = |name: &str| {
            let value = mission.values.get(name);
            value.and_then(|value| value.as_integer()).unwrap_or_default()
        };
        let squad = mission.values.get("ally_squad");
        let squad = squad.and_then(|squad| squad.as_array()).into_iter().flatten();
        Self {
            mission: id,
            // Each bit is a level.
            level: number("difficulties").trailing_zeros().into(),
            place: number("place"),
            ally: number("ally"),
            ally_skill: number("ally_skill"),
            ally_squad: squad
                .filter_map(|borg| borg.as_str().map(ToOwned::to_owned))
                .collect(),
        }
    }

    /// What the player has kept when only this mission of a library waits for him, where he is on the map.
    ///
    /// Every other mission is known and closed: the campaign opens those it does not know yet when their time has come.
    #[must_use]
    pub fn saved(&self, library: &ContentLibrary) -> SavedData {
        let missions = library.missions.keys().map(ToString::to_string);
        let missions = missions.map(|id| {
            let mission = unplayed_mission(id == self.mission);
            (id.into(), mission.into())
        });
        let force = Map::from([
            ("name".into(), PLAYER_NAME.into()),
            ("units".into(), Array::from([FIRST_NUMBER.into()]).into()),
        ]);
        let campaign = Map::from([
            ("name".into(), PLAYER_NAME.into()),
            ("is_begun".into(), true.into()),
            ("is_over".into(), false.into()),
            ("level".into(), self.level.into()),
            ("builds_force".into(), true.into()),
            ("awaits_garage".into(), false.into()),
            ("place".into(), self.place.into()),
            ("previous".into(), self.place.into()),
            ("home".into(), self.place.into()),
            ("open".into(), Array::from([self.place.into()]).into()),
            ("missions".into(), missions.collect::<Map>().into()),
            ("owned".into(), Array::from([first_unit().into()]).into()),
            ("next_number".into(), (FIRST_NUMBER + 1).into()),
            ("forces".into(), Array::from([force.into()]).into()),
            // Position of the force that fights.
            ("force".into(), NOTHING.into()),
        ]);
        let saved = SavedData::default();
        saved.set(CAMPAIGN.to_owned(), campaign.into());
        saved
    }

    /// What the map tells the screen that comes before the battle.
    #[must_use]
    pub fn battle(&self) -> Map {
        let squad = self.ally_squad.iter().map(|borg| Dynamic::from(borg.clone()));
        Map::from([
            ("mission".into(), self.mission.clone().into()),
            ("level".into(), self.level.into()),
            // The time of the day the campaign starts at.
            ("time".into(), NOTHING.into()),
            ("name".into(), PLAYER_NAME.into()),
            ("squad".into(), Array::from([first_unit().into()]).into()),
            ("ally".into(), self.ally.into()),
            ("ally_skill".into(), self.ally_skill.into()),
            ("ally_squad".into(), squad.collect::<Array>().into()),
            ("mode".into(), "play".into()),
        ])
    }
}

/// A mission that has never been played.
fn unplayed_mission(is_open: bool) -> Map {
    let mut mission = Map::from([
        ("is_open".into(), is_open.into()),
        ("is_done".into(), false.into()),
    ]);
    let counts = [
        "wins",
        "losses",
        "tries",
        "opens_in",
        "closes_after",
        "ticks_open",
        "ticks_done",
    ];
    mission.extend(counts.map(|count| (count.into(), NOTHING.into())));
    mission
}

/// The first borg of the player.
fn first_unit() -> Map {
    let (borg, colour) = FIRST_BORG;
    Map::from([
        ("number".into(), FIRST_NUMBER.into()),
        ("borg".into(), borg.into()),
        ("colour".into(), colour.into()),
        ("level".into(), NOTHING.into()),
        ("experience".into(), NOTHING.into()),
        ("is_new".into(), false.into()),
    ])
}
