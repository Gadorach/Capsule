//! What the cameras show of the borgs that arrive, before anyone plays.

use capsule_rehearsal::game::RehearsedGame;
use capsule_rehearsal::game::memory::word;
use capsule_screen::input::ScreenButton;

use super::played_session::PlayedSession;
use crate::battle::report::BattleReport;
use crate::tested_discs::discs;

/// The battle whose first opponent is shown while everything goes on, the one where the player becomes a giant, and the last one.
const SHOWN: &str = "mission_004";
const GROWN: &str = "mission_021";
const LAST: &str = "mission_163";
/// Ticks the first opponent is shown.
const SHOWN_TICKS: usize = 56 + 180;
/// Least ticks the last battle shows its borgs, and those after which the player asks to leave.
const LAST_TICKS: usize = 1_900;
const LEFT_TICKS: usize = 40;
/// Ticks after which every battle has started, and those that are played then.
const LONGEST_OPENING: usize = 6_000;
const PLAYED_TICKS: usize = 600;

/// Every tick of a battle until it has been played a while, the player asking to leave what its opening shows after some of them.
fn opening(game: &mut PlayedSession, mission: &str, leaves_after: Option<usize>) -> Vec<BattleReport> {
    let request = format!(
        r#"#{{
            mission: "{mission}", level: 0, time: 0, mode: "play", name: "",
            squad: [#{{ number: 1, borg: "pl0615", colour: "normal", level: 0 }}],
            ally: 0, ally_skill: 0, ally_squad: [],
        }}"#
    );
    game.open_battle(&request).expect("the battle of a mission");
    let mut reports = Vec::new();
    let mut played = 0;
    for _ in 0..LONGEST_OPENING {
        let is_played = word(game.memory(), &["lead", "state"]) == "playing";
        played += usize::from(is_played);
        if played > PLAYED_TICKS {
            return reports;
        }
        let leaves = !is_played && leaves_after.is_some_and(|ticks| watched(&reports) >= ticks);
        let buttons = leaves.then_some(ScreenButton::Start);
        let result = game.advance(buttons.as_slice());
        result.unwrap_or_else(|error| panic!("{mission}: {error:?}"));
        reports.extend(game.view().map(|battle| battle.report().clone()));
    }
    panic!("{mission} never starts");
}

/// Ticks for which something else than the unit of a player has been shown.
fn watched(reports: &[BattleReport]) -> usize {
    let is_watching = |report: &&BattleReport| report.seats.iter().any(|seat| seat.is_watching);
    reports.iter().filter(is_watching).count()
}

#[test]
fn borgs_are_shown_before_a_battle_and_change_nothing_of_it() {
    for disc in discs() {
        let mut games = [1, 1].map(|seed| {
            let game = PlayedSession::new(&disc, "title", seed);
            game.unwrap_or_else(|error| panic!("{error:?}"))
        });
        for mission in [SHOWN, GROWN, LAST] {
            let [first, second] = games.each_mut().map(|game| opening(game, mission, None));
            assert_eq!(first.len(), second.len(), "{mission}");
            let differs = first
                .iter()
                .zip(&second)
                .position(|(first, second)| first != second);
            assert_eq!(differs, None, "{mission}");
            match mission {
                SHOWN => {
                    assert_eq!(watched(&first), SHOWN_TICKS);
                    assert!(first.iter().all(|report| !report.stands_still));
                }
                LAST => assert!(watched(&first) > LAST_TICKS, "{}", watched(&first)),
                _ => {}
            }
        }
        let left = watched(&opening(&mut games[0], LAST, Some(LEFT_TICKS)));
        // The screen hears the button once the battle has gone on for this tick.
        assert_eq!(left, LEFT_TICKS + 1);
    }
}
