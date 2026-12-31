use std::collections::BTreeMap;

use capsule_content::definition::common::{DefinitionId, LocalisedText};
use capsule_content::library::ContentLibrary;

use crate::battle::BattleView;
use crate::screen::ScreenView;

/// The name of the borg of the first player.
const BORG: &str = "borg";
/// The identifier of the stage of the battle.
const STAGE: &str = "stage";
/// The title of the mission, for one whose title is a text.
const MISSION: &str = "mission";
/// The commanders of the machine who fight for the player.
const ALLY: &str = "ally";
/// Those who fight against the player.
const OPPONENTS: &str = "opponents";

/// The value of a mission that is its title.
const TITLE: &str = "title";
/// What is between the names of two commanders.
const BETWEEN_NAMES: &str = " & ";

/// The words that a line can hold: those that the screen tells, and what the others are during a battle.
pub(super) fn known_words(
    library: &ContentLibrary,
    screen: Option<&ScreenView>,
    battle: Option<&BattleView>,
) -> BTreeMap<String, String> {
    let mut known = screen.map(ScreenView::told).unwrap_or_default();
    let Some(battle) = battle else {
        return known;
    };
    let cast = battle.cast();
    let borg = battle.player().map(|unit| &unit.profile().id);
    let borg = borg.and_then(|borg| library.borgs.get(borg));
    let mission = cast
        .mission
        .as_ref()
        .and_then(|mission| library.missions.get(mission));
    // The titles of the disc are pictures, which only have a number.
    let title = mission.and_then(|mission| mission.values.get(TITLE)?.clone().try_into().ok());
    let words = [
        (BORG, borg.and_then(|borg| told(library, &borg.name))),
        (STAGE, Some(cast.stage.to_string())),
        (
            MISSION,
            title.and_then(|title: LocalisedText| told(library, &title)),
        ),
        (ALLY, names(library, &cast.allies)),
        (OPPONENTS, names(library, &cast.opponents)),
    ];
    let words = words.into_iter();
    known.extend(words.filter_map(|(word, told)| Some((word.to_owned(), told?))));
    known
}

/// The names of the commanders who have one, or nothing when nobody has.
fn names(library: &ContentLibrary, commanders: &[DefinitionId]) -> Option<String> {
    let commanders = commanders.iter().filter_map(|id| library.commanders.get(id));
    let names: Vec<_> = commanders
        .filter_map(|commander| told(library, &commander.name))
        .collect();
    (!names.is_empty()).then(|| names.join(BETWEEN_NAMES))
}

/// A text in the language of the player, or nothing when it is empty.
fn told(library: &ContentLibrary, text: &LocalisedText) -> Option<String> {
    let text = text.in_languages(library.languages.iter().map(String::as_str))?;
    (!text.is_empty()).then(|| text.to_owned())
}
