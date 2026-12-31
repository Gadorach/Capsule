use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::common::{DefinitionId, LocalisedText};

/// What surrounds a word that only the game knows, in a line or in the name of a picture.
const WORD_START: char = '{';
const WORD_END: char = '}';

/// What the friends of the player see of the game on Discord.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresenceDefinition {
    /// Identifier of the application Discord names the game by.
    pub application: String,
    /// Names of the pictures the application has on Discord: the others are never shown.
    #[serde(default)]
    pub pictures: BTreeSet<String>,
    /// The picture in the corner of the others, whatever is there.
    #[serde(default)]
    pub badge: Option<PresencePicture>,
    /// What is told while a screen is there.
    #[serde(default)]
    pub screens: BTreeMap<DefinitionId, PresenceMoment>,
    /// What is told of some missions before what is told of the screen they are fought on.
    #[serde(default)]
    pub special: Vec<PresenceMission>,
    /// What is told the rest of the time.
    #[serde(default)]
    pub elsewhere: PresenceMoment,
}

/// The two lines that some missions have for them.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PresenceMission {
    /// The missions.
    pub missions: BTreeSet<DefinitionId>,
    /// The first line.
    pub first: Vec<LocalisedText>,
    /// The second line.
    pub second: Vec<LocalisedText>,
}

/// What a battle or a screen has to be told about.
#[derive(Debug, Clone, Copy, Default)]
pub struct PresenceSubject<'a> {
    /// The screen that is there.
    pub screen: Option<&'a DefinitionId>,
    /// The mission that is fought.
    pub mission: Option<&'a DefinitionId>,
}

/// The two lines under the name of the game, and the pictures beside them.
/// The first wording of a line whose words are all known is the one that is told.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PresenceMoment {
    /// The first line.
    pub first: Vec<LocalisedText>,
    /// The second line.
    pub second: Vec<LocalisedText>,
    /// The large picture: the first one the application has is shown.
    pub pictures: Vec<PresencePicture>,
    /// The picture in its corner, before the one that is there whatever is told.
    pub badge: Option<PresencePicture>,
    /// Whether a player who is online and alone waits for others there, who can come from Discord.
    pub waits_for_others: bool,
}

/// A picture of the application on Discord.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresencePicture {
    /// Its name there, which can hold words that only the game knows.
    pub name: String,
    /// What it is, for those who point at it.
    #[serde(default)]
    pub text: LocalisedText,
}

impl PresenceDefinition {
    /// What is told while a screen is there, or while there is none.
    #[must_use]
    pub fn moment(&self, screen: Option<&DefinitionId>) -> &PresenceMoment {
        let moment = screen.and_then(|screen| self.screens.get(screen));
        moment.unwrap_or(&self.elsewhere)
    }

    /// Both lines in the first of `languages` they exist in, with the words that are known.
    #[must_use]
    pub fn told(
        &self,
        subject: PresenceSubject<'_>,
        languages: &[String],
        words: &BTreeMap<&str, &str>,
    ) -> [Option<String>; 2] {
        let moment = self.moment(subject.screen);
        let is_fought = |special: &&PresenceMission| {
            let mission = subject.mission;
            mission.is_some_and(|mission| special.missions.contains(mission))
        };
        let special = || self.special.iter().filter(is_fought);
        [
            told_line(
                special().flat_map(|special| &special.first).chain(&moment.first),
                languages,
                words,
            ),
            told_line(
                special()
                    .flat_map(|special| &special.second)
                    .chain(&moment.second),
                languages,
                words,
            ),
        ]
    }

    /// The whole name of a picture, if its words are known and the application has it.
    #[must_use]
    pub fn picture_name(&self, picture: &PresencePicture, words: &BTreeMap<&str, &str>) -> Option<String> {
        filled(&picture.name, words).filter(|name| self.pictures.contains(name))
    }
}

/// The first wording whose words are all known, in the first of `languages` it exists in.
fn told_line<'a>(
    mut wordings: impl Iterator<Item = &'a LocalisedText>,
    languages: &[String],
    words: &BTreeMap<&str, &str>,
) -> Option<String> {
    wordings.find_map(|wording| {
        let wording = wording.in_languages(languages.iter().map(String::as_str))?;
        filled(wording, words)
    })
}

/// A wording with its words, or nothing when one of them is not known.
fn filled(wording: &str, words: &BTreeMap<&str, &str>) -> Option<String> {
    let mut told = String::new();
    let mut rest = wording;
    while let Some((before, after)) = rest.split_once(WORD_START) {
        let (word, after) = after.split_once(WORD_END)?;
        told.push_str(before);
        told.push_str(words.get(word)?);
        rest = after;
    }
    told.push_str(rest);
    Some(told)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layer::typed_text;

    const TEXT: &str = r#"
        application = "1"
        elsewhere = { first = [{ en = "In the menus", fr = "Dans les menus" }] }

        [screens.campaign_battle]
        first = [{ en = "Campaign" }]
        second = [{ en = "Plays {borg}", fr = "Joue {borg}" }, { en = "Fights" }]

        [[special]]
        missions = ["mission_057"]
        first = [{ en = "Trains with {opponents}" }]
    "#;

    #[test]
    fn a_screen_that_nothing_is_told_of_is_like_the_rest() {
        let presence: PresenceDefinition = typed_text(TEXT).expect("a valid definition");
        let battle = "campaign_battle".parse().expect("a valid name");
        let garage = "garage".parse().expect("a valid name");
        assert_eq!(presence.moment(Some(&garage)), &presence.elsewhere);
        assert_eq!(presence.moment(None), &presence.elsewhere);
        assert_ne!(presence.moment(Some(&battle)), &presence.elsewhere);
    }

    #[test]
    fn the_first_wording_whose_words_are_known_is_told() {
        let presence: PresenceDefinition = typed_text(TEXT).expect("a valid definition");
        let screen = presence.screens.keys().next();
        let told = |languages: &[&str], words| {
            let languages: Vec<_> = languages.iter().map(ToString::to_string).collect();
            let subject = PresenceSubject {
                screen,
                mission: None,
            };
            presence.told(subject, &languages, &BTreeMap::from_iter(words))
        };
        let line = |text: &str| Some(text.to_owned());
        assert_eq!(
            told(&["fr", "en"], vec![("borg", "G ROUGE")]),
            [line("Campaign"), line("Joue G ROUGE")]
        );
        assert_eq!(told(&["en"], Vec::new()), [line("Campaign"), line("Fights")]);
        assert_eq!(
            presence.told(PresenceSubject::default(), &[], &BTreeMap::new()),
            [line("In the menus"), None]
        );
    }

    #[test]
    fn a_special_mission_has_lines_of_its_own() {
        let presence: PresenceDefinition = typed_text(TEXT).expect("a valid definition");
        let first = |mission: &str, words: &[(&'static str, &'static str)]| {
            let mission = mission.parse().expect("a valid name");
            let subject = PresenceSubject {
                screen: presence.screens.keys().next(),
                mission: Some(&mission),
            };
            let [first, _] = presence.told(subject, &[], &words.iter().copied().collect());
            first.expect("a first line")
        };
        let words = [("opponents", "MANA")];
        assert_eq!(first("mission_057", &words), "Trains with MANA");
        assert_eq!(first("mission_057", &[]), "Campaign");
        assert_eq!(first("mission_008", &words), "Campaign");
    }

    #[test]
    fn only_the_pictures_of_the_application_have_a_name() {
        let presence: PresenceDefinition = typed_text(
            r#"
                application = "1"
                pictures = ["arena_st00", "story"]
                elsewhere = { pictures = [{ name = "arena_{stage}" }, { name = "story" }] }
            "#,
        )
        .expect("a valid definition");
        let names = |words: &[(&'static str, &'static str)]| {
            let words = words.iter().copied().collect();
            let pictures = presence.elsewhere.pictures.iter();
            pictures
                .filter_map(|picture| presence.picture_name(picture, &words))
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&[("stage", "st00")]), ["arena_st00", "story"]);
        assert_eq!(names(&[("stage", "bathroom")]), ["story"]);
        assert_eq!(names(&[]), ["story"]);
    }

    #[test]
    fn a_word_that_never_ends_is_not_told() {
        let words = BTreeMap::from([("borg", "G RED")]);
        assert_eq!(
            filled("{borg}, {borg}!", &words).as_deref(),
            Some("G RED, G RED!")
        );
        assert_eq!(filled("Plays {borg", &words), None);
    }
}
