//! What the units have at each level and in each colour.

use capsule_content::definition::borg::LevelGrowth;
use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;

use crate::duel::{Duel, attack_every};
use crate::support::{Spawner, battle, libraries, libraries_with};

/// Hit points of a unit that has just come, then how many times it can shoot.
fn starts_with(library: &ContentLibrary, borg: &str, colour: &str, level: i32) -> (f32, u32) {
    let mut battle = battle(library);
    let id = borg.parse().expect("a valid name");
    let mut unit = Spawner::new(library).spawn(&mut battle, &id);
    unit.colour = colour.to_owned();
    unit.level = level;
    let unit = battle.spawn(unit).expect("a borg that starts");
    let state = battle.unit(unit).expect("the unit").state();
    assert_eq!(state.health, state.maximum_health);
    let shots = state.ammunition["shot"];
    assert_eq!(shots.count, shots.definition.initial);
    (state.health, shots.definition.maximum)
}

#[test]
fn a_unit_has_the_ammunition_of_its_colour_and_its_level() {
    for library in libraries() {
        let shots = |colour, level| starts_with(library, "pl0615", colour, level).1;
        assert_eq!(shots("normal", 0), 5);
        assert_eq!(shots("normal", 9), 8);
        assert_eq!(shots("gold", 9), 10);
    }
}

#[test]
fn a_unit_whose_level_no_battle_gives_has_what_is_there_on_the_disc() {
    for library in libraries() {
        let ninja = |level| starts_with(library, "pl0000", "normal", level);
        assert_eq!(ninja(-128), (17_530.0, 17_583));
        assert_eq!(ninja(-127).0, 0.0);
        // The next levels go on in the rows of the other colours, then in those of the next borg.
        assert_eq!(ninja(10), (200.0, 10));
        assert_eq!(ninja(20), (200.0, 30));
    }
}

#[test]
fn a_borg_grows_past_its_last_level_when_the_rules_say_how() {
    let growth = LevelGrowth {
        health: 0.5,
        strikes: 0.1,
    };
    for mut library in libraries_with("none") {
        for rules in library.rules.values_mut() {
            rules.level_growth = Some(growth);
        }
        let ninja = |level| starts_with(&library, "pl0000", "normal", level);
        let (last, shots) = ninja(9);
        assert_eq!(ninja(9), starts_with(&libraries()[0], "pl0000", "normal", 9));
        assert_eq!(ninja(10), ((last * 1.5).floor(), shots));
        assert_eq!(ninja(13), ((last * 3.0).floor(), shots));
    }
}

#[test]
fn a_unit_below_the_first_level_attacks_like_the_others() {
    /// Time in which the ninja shoots its arrow, or throws what its special attack does.
    const LONGEST: u32 = 60;
    let attacks = [
        UnitCommand {
            attack: true,
            ..UnitCommand::default()
        },
        UnitCommand {
            special: true,
            ..UnitCommand::default()
        },
    ];
    for library in libraries() {
        for (command, ammunition) in attacks.into_iter().zip(["shot", "special"]) {
            let mut battle = battle(library);
            let id = "pl0002".parse().expect("a valid name");
            let mut unit = Spawner::new(library).spawn(&mut battle, &id);
            unit.colour = "silver".to_owned();
            unit.level = -1;
            let mut duel = Duel::between(battle, unit, 1000.0);
            let left = |duel: &Duel| duel.state(duel.fighter).ammunition[ammunition].count;
            let before = left(&duel);
            duel.run(1, |_| command);
            let leaves = (0..LONGEST).any(|_| {
                duel.run(1, |_| UnitCommand::default());
                !duel.battle.projectiles().is_empty()
            });
            assert!(leaves, "nothing leaves with the {ammunition}");
            assert_eq!(left(&duel), before - 1);
        }
    }
}

#[test]
fn a_unit_the_disc_does_not_know_has_what_it_has_at_its_nearest_level() {
    let id = "pl0000".parse().expect("a valid name");
    for mut library in libraries_with("none") {
        for levels in library.stray_levels.values_mut() {
            levels.borgs.remove(&id);
        }
        let health = |level| starts_with(&library, "pl0000", "normal", level).0;
        assert_eq!([-128, 10].map(health), [150.0, 195.0]);
    }
}

#[test]
fn a_unit_without_any_hit_points_stands_until_it_is_hit_and_costs_nothing() {
    /// Time in which the ninja reaches the other one.
    const LONGEST: u32 = 600;
    for library in libraries() {
        let mut spawner = Spawner::new(library);
        let mut battle = spawner.battle();
        let id = "pl0000".parse().expect("a valid name");
        let fighter = spawner.spawn(&mut battle, &id);
        let mut victim = fighter.clone();
        victim.level = -127;
        let mut duel = Duel::against(battle, fighter, victim, 200.0);
        let energy = duel.battle.teams()[&1].energy;
        let state = duel.state(duel.victim);
        assert_eq!((state.health, state.is_defeated), (0.0, false));
        let is_defeated = (0..LONGEST).any(|tick| {
            duel.run(1, |_| attack_every(20)(tick));
            duel.state(duel.victim).is_defeated
        });
        assert!(is_defeated);
        assert_eq!(duel.battle.teams()[&1].energy, energy);
    }
}
