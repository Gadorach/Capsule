//! What ends a battle, and what the winners then do.

use std::collections::{BTreeMap, BTreeSet};

use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::{BattleOutcome, LastBlow, Viewer};
use capsule_simulation::input::UnitCommand;
use glam::Vec3;

use crate::duel::{Duel, attack_every};
use crate::support::{battle, libraries, libraries_with, spawn, with_frail};

const NINJA: &str = "pl0000";
const GUNMAN: &str = "pl0100";
const KNIGHT: &str = "pl0203";
const CLOSE: f32 = 200.0;
const LONGEST_FIGHT: u32 = 3000;
/// Ticks in which a unit ends what it was doing.
const CALM_TICKS: u32 = 200;
/// Weapon of a ninja whose sword is put away.
const SHEATHED: u32 = 1;
/// Ticks in which a winner has ended its pose.
const LONGEST_POSE: u32 = 600;

/// The rules of the disc with teams that lose as soon as one of their units is defeated.
fn weak(mut library: ContentLibrary) -> ContentLibrary {
    for rules in library.rules.values_mut() {
        rules.force.energy = 1.0;
    }
    library
}

/// The fighter attacks until it has won.
fn win(duel: &mut Duel) {
    let has_ended = (0..LONGEST_FIGHT).any(|tick| {
        duel.run(1, |_| attack_every(20)(tick));
        duel.battle.outcome().is_some()
    });
    assert!(has_ended);
    assert_eq!(duel.battle.outcome(), Some(BattleOutcome::Won(0)));
}

#[test]
fn the_last_blow_is_known_and_the_winner_shows_it() {
    for library in libraries_with("none").into_iter().map(weak) {
        let ninja = NINJA.parse().expect("a valid name");
        let mut duel = Duel::new(&library, &ninja, CLOSE);
        assert_eq!(duel.battle.last_blow(), None);
        duel.battle.celebrate();
        duel.run(CALM_TICKS, |_| UnitCommand::default());
        assert_ne!(
            duel.state(duel.fighter).body.action,
            "victory",
            "nobody has won yet"
        );
        win(&mut duel);
        let blow = LastBlow {
            victim: duel.victim,
            striker: Some(duel.fighter),
        };
        assert_eq!(duel.battle.last_blow(), Some(blow));
        duel.battle.celebrate();
        duel.run(CALM_TICKS, |_| UnitCommand::default());
        let body = &duel.state(duel.fighter).body;
        assert_eq!(body.action, "victory");
        assert_eq!(
            body.sequence.weapon, SHEATHED,
            "the sword does not stay in the hand"
        );
    }
}

#[test]
fn a_gunman_that_has_won_goes_through_its_whole_pose_in_silence() {
    for library in libraries_with("none").into_iter().map(weak) {
        let gunman = GUNMAN.parse().expect("a valid name");
        let steps = library.borgs[&gunman].sequences["victory"].steps.len();
        let mut duel = Duel::new(&library, &gunman, CLOSE);
        win(&mut duel);
        duel.battle.celebrate();
        let mut seen = BTreeSet::new();
        for _ in 0..LONGEST_POSE {
            duel.run(1, |_| UnitCommand::default());
            let body = &duel.state(duel.fighter).body;
            if body.action == "victory" {
                seen.insert(body.sequence.step);
            }
            assert!(duel.battle.sounds().is_empty());
        }
        assert!(steps > 5);
        assert_eq!(seen, (0..steps).collect());
    }
}

#[test]
fn a_heavy_knight_that_has_won_raises_dust_from_the_floor_with_its_feet() {
    for library in libraries_with("none").into_iter().map(weak) {
        let library = with_frail(library, NINJA);
        let mut battle = battle(&library);
        let [knight, ninja] =
            [KNIGHT, NINJA].map(|borg| spawn(&library, &mut battle, &borg.parse().expect("a valid name")));
        let mut duel = Duel::against(battle, knight, ninja, CLOSE);
        win(&mut duel);
        duel.battle.celebrate();
        let viewer = Viewer {
            eye: Vec3::ZERO,
            height: Vec3::Y,
        };
        let mut heights = Vec::new();
        for _ in 0..LONGEST_POSE {
            duel.run(1, |_| UnitCommand::default());
            let floor = duel.state(duel.fighter).position.y;
            let effects = duel.battle.effects().iter();
            let dusts = effects.filter(|effect| effect.id.as_str() == "heavy_step_dust");
            let sights = dusts.flat_map(|dust| dust.sights(viewer, 1.0));
            heights.extend(sights.map(|sight| sight.placement.translation.y - floor));
        }
        assert!(!heights.is_empty());
        assert!(heights.iter().all(|height| height.abs() < 1.0), "{heights:?}");
    }
}

#[test]
fn a_borg_with_a_pose_takes_it_from_where_it_rests() {
    for library in libraries() {
        let winners = library.borgs.iter();
        let winners = winners.filter(|(_, borg)| borg.sequences.contains_key("victory"));
        let mut rests = BTreeMap::<_, Vec<_>>::new();
        for (id, borg) in winners {
            rests.entry(&borg.actions["idle"]).or_default().push(id);
        }
        assert!(!rests.is_empty());
        for (rest, winners) in rests {
            let is_left = library.actions[rest].transitions.contains_key("victory");
            assert!(is_left, "{rest} keeps {winners:?}");
        }
    }
}
