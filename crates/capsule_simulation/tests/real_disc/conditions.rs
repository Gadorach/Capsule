//! What some hits give lasts for a while, then is gone.

use std::collections::BTreeSet;

use capsule_content::definition::borg::combat::StrikeDefinition;
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::Battle;
use capsule_simulation::input::UnitCommand;

use crate::duel::Duel;
use crate::support::{Spawner, battle, libraries, spawn};

/// Distance of the target.
const DISTANCE: f32 = 700.0;
/// Ticks an attack takes at most to touch it.
const LONGEST_ATTACK: u32 = 240;
/// Distance at most from a unit to the shield that stays ahead of it.
const NEAR_SHIELD: f32 = 400.0;
/// A borg whose shots go straight on.
const SHOOTER: &str = "pl0406";
/// What a curse turns a unit into.
const CURSED_FORM: &str = "pl0f06";
/// A borg that withstands nothing.
const PLAIN_VICTIM: &str = "pl0615";
/// A borg that withstands the spells.
const RESISTANT_VICTIM: &str = "pl0500";

/// Whether all of this has been seen.
fn has_seen(duel: &Duel, effects: &[&str]) -> bool {
    effects.iter().all(|&effect| duel.effects.contains(effect))
}

/// The command of the special button.
fn special() -> UnitCommand {
    UnitCommand {
        special: true,
        ..UnitCommand::default()
    }
}

/// The command of the shot button.
fn shot() -> UnitCommand {
    UnitCommand {
        attack: true,
        ..UnitCommand::default()
    }
}

/// A borg in front of another one that does nothing.
fn duel(library: &ContentLibrary, borg: &str, victim: &str) -> Duel {
    duel_at(library, [borg, victim], DISTANCE)
}

/// Two borgs at a distance from each other, the second one of which does nothing.
fn duel_at(library: &ContentLibrary, borgs: [&str; 2], distance: f32) -> Duel {
    let mut battle = battle(library);
    let [fighter, victim] = borgs.map(|id| spawn(library, &mut battle, &id.parse().expect("a valid name")));
    Duel::against(battle, fighter, victim, distance)
}

/// A borg whose hits are changed in front of another one that does nothing.
fn altered_duel(library: &ContentLibrary, change: impl Fn(&mut StrikeDefinition)) -> Duel {
    let mut battle = battle(library);
    let mut spawner = Spawner::new(library);
    // The battle knows what they turn into.
    for name in [SHOOTER, PLAIN_VICTIM, CURSED_FORM] {
        spawner.spawn(&mut battle, &name.parse().expect("a valid name"));
    }
    let [fighter, victim] = [SHOOTER, PLAIN_VICTIM].map(|name| {
        let id = name.parse().expect("a valid name");
        let mut borg = library.borgs[&id].clone();
        if name == SHOOTER {
            borg.strikes.values_mut().for_each(&change);
        }
        spawner.spawn_borg(&battle, &id, borg)
    });
    Duel::against(battle, fighter, victim, DISTANCE)
}

/// Presses a button until the victim has a condition, or until the attack is over.
fn give(duel: &mut Duel, button: UnitCommand, condition: &str) -> bool {
    (0..LONGEST_ATTACK).any(|tick| {
        duel.run(1, |_| if tick == 0 { button } else { UnitCommand::default() });
        duel.state(duel.victim).conditions.contains_key(condition)
    })
}

#[test]
fn a_spell_changes_the_size_of_its_target_for_a_while() {
    for library in libraries() {
        for (borg, size, flash) in [
            ("pl0902", 1.4, "growth_flash"),
            ("pl0907", 0.81, "shrinking_flash"),
        ] {
            let mut duel = duel(library, borg, PLAIN_VICTIM);
            assert!(give(&mut duel, special(), "resized"), "{borg}");
            duel.run(60, |_| UnitCommand::default());
            let changed = duel.state(duel.victim).size;
            assert!((changed - size).abs() < 1e-3, "{borg} {changed}");
            assert!(has_seen(&duel, &[flash]), "{borg} {:?}", duel.effects);
            duel.run(900, |_| UnitCommand::default());
            let state = duel.state(duel.victim);
            assert!(
                state.conditions.is_empty() && state.size == 1.0,
                "{borg} {}",
                state.size
            );
        }
    }
}

#[test]
fn a_borg_that_withstands_a_spell_does_not_change() {
    for library in libraries() {
        let mut duel = duel(library, "pl0907", RESISTANT_VICTIM);
        let mut is_withstood = false;
        for tick in 0..LONGEST_ATTACK {
            duel.run(1, |_| {
                if tick == 0 {
                    special()
                } else {
                    UnitCommand::default()
                }
            });
            is_withstood |= duel.battle.hits().iter().any(|hit| hit.is_withstood);
        }
        assert!(is_withstood && duel.state(duel.victim).size == 1.0);
        assert!(has_seen(&duel, &["withstood_flash"]), "{:?}", duel.effects);
        assert!(!has_seen(&duel, &["shrinking_flash"]), "{:?}", duel.effects);
    }
}

#[test]
fn poison_takes_a_hit_point_every_half_a_second() {
    for library in libraries() {
        let mut duel = duel(library, "pl050b", PLAIN_VICTIM);
        assert!(give(&mut duel, shot(), "poisoned"));
        // The attack goes on for a while.
        duel.run(90, |_| UnitCommand::default());
        let before = duel.state(duel.victim).health;
        duel.run(300, |_| UnitCommand::default());
        assert_eq!(before - duel.state(duel.victim).health, 10.0);
        assert!(has_seen(&duel, &["poison_puff"]), "{:?}", duel.effects);
    }
}

#[test]
fn a_song_makes_its_target_dizzy() {
    for library in libraries() {
        let mut duel = duel(library, "pl0904", PLAIN_VICTIM);
        assert!(give(&mut duel, special(), "dizzy"));
        duel.run(1, |_| UnitCommand::default());
        assert!(duel.state(duel.victim).is_aimless);
        duel.run(1200, |_| UnitCommand::default());
        assert!(!duel.state(duel.victim).is_aimless);
        assert!(has_seen(&duel, &["dizzy_stars"]), "{:?}", duel.effects);
    }
}

#[test]
fn ice_holds_its_target_until_it_breaks() {
    /// Distance from which nobody strikes instead of shooting.
    const SHOOTING_DISTANCE: f32 = 1200.0;
    for library in libraries() {
        for borg in ["pl050a", "pl0b01"] {
            let mut duel = duel_at(library, [borg, PLAIN_VICTIM], SHOOTING_DISTANCE);
            assert!(give(&mut duel, shot(), "iced"), "{borg}");
            duel.run(100, |_| UnitCommand::default());
            assert_eq!(duel.state(duel.victim).body.role, "iced", "{borg}");
            assert_eq!(duel.state(duel.victim).body.action.as_str(), "iced", "{borg}");
            duel.run(300, |_| UnitCommand::default());
            assert_ne!(duel.state(duel.victim).body.role, "iced", "{borg}");
            assert!(
                has_seen(&duel, &["ice_block", "ice_block_end"]),
                "{borg}: {:?}",
                duel.effects
            );
        }
    }
}

#[test]
fn a_unit_that_struggles_in_the_ice_is_shaken_but_never_turned() {
    /// Joint that holds the whole body.
    const BODY: usize = 1;
    /// Distance from which nobody strikes instead of shooting.
    const SHOOTING_DISTANCE: f32 = 1200.0;
    /// Ticks between two orders of the unit.
    const PERIOD: u32 = 10;
    /// How far each of them shakes it.
    const SHAKE: f32 = 5.0;
    for library in libraries() {
        let mut duel = duel_at(library, ["pl0b01", PLAIN_VICTIM], SHOOTING_DISTANCE);
        assert!(give(&mut duel, shot(), "iced"));
        duel.fighter = duel.victim;
        let facing = duel.state(duel.victim).facing;
        let mut places = Vec::new();
        for _ in 0..3 {
            duel.run(PERIOD, |tick| UnitCommand {
                jump: tick == 0,
                ..UnitCommand::default()
            });
            let shift = duel.state(duel.victim).joint_shifts.get(&BODY).copied();
            places.extend(shift);
        }
        assert_eq!(duel.state(duel.victim).facing, facing);
        assert!(places.iter().any(|place| (place.length() - SHAKE).abs() < 0.01));
        assert!(
            places
                .windows(2)
                .any(|pair| pair[0].distance(pair[1]) > SHAKE / 2.0)
        );
        duel.run(300, |_| UnitCommand::default());
        let shift = duel.state(duel.victim).joint_shifts.get(&BODY);
        assert!(shift.is_none_or(|shift| shift.length() == 0.0));
    }
}

#[test]
fn a_unit_turned_into_another_borg_is_itself_again_after_a_while() {
    for library in libraries() {
        let curse = |strike: &mut StrikeDefinition| {
            strike.gives.insert("cursed".into(), 1);
        };
        for (mut duel, button, condition, form) in [
            (
                duel(library, "pl0901", PLAIN_VICTIM),
                special(),
                "bewitched",
                "pl0f05",
            ),
            (altered_duel(library, curse), shot(), "cursed", CURSED_FORM),
        ] {
            assert!(give(&mut duel, button, condition), "{condition}");
            let health = duel.state(duel.victim).health;
            duel.run(30, |_| UnitCommand::default());
            assert_eq!(duel.state(duel.victim).form, form, "{condition}");
            assert_eq!(duel.state(duel.victim).health, health, "{condition}");
            assert!(duel.state(duel.victim).arrival.is_some(), "{condition}");
            duel.run(60, |_| UnitCommand::default());
            assert!(duel.state(duel.victim).arrival.is_none(), "{condition}");
            duel.run(1000, |_| UnitCommand::default());
            assert_eq!(duel.state(duel.victim).form, PLAIN_VICTIM, "{condition}");
            assert!(
                has_seen(&duel, &["curse_flash", "return_flash"]),
                "{condition} {:?}",
                duel.effects
            );
        }
    }
}

#[test]
fn a_unit_takes_the_form_of_what_it_strikes_for_a_while() {
    for library in libraries() {
        let mut duel = altered_duel(library, |strike| {
            strike.earns.insert("mimicking".into(), 1);
        });
        duel.run(1, |_| shot());
        duel.run(LONGEST_ATTACK, |_| UnitCommand::default());
        assert_eq!(duel.state(duel.fighter).form, PLAIN_VICTIM);
        duel.run(1000, |_| UnitCommand::default());
        assert_eq!(duel.state(duel.fighter).form, SHOOTER);
        assert!(has_seen(&duel, &["change_flash"]), "{:?}", duel.effects);
    }
}

#[test]
fn a_shield_stays_with_the_unit_it_touches() {
    for library in libraries() {
        for borg in ["pl0903", "pl090a"] {
            let mut duel = duel(library, borg, PLAIN_VICTIM);
            duel.run(1, |_| special());
            duel.run(200, |_| UnitCommand::default());
            let shields = duel.battle.projectiles();
            let near = shields
                .iter()
                .map(|shield| (shield.position - duel.state(duel.victim).position).length());
            let near: Vec<f32> = near.collect();
            assert!(near.len() == 1 && near[0] < NEAR_SHIELD, "{borg} {near:?}");
            duel.run(700, |_| UnitCommand::default());
            assert!(duel.battle.projectiles().is_empty(), "{borg}");
        }
    }
}

/// A shield that stands some hits, once it stays with a unit that is about to shoot at it.
fn shield_near_a_shooter(library: &ContentLibrary, health: f32) -> Duel {
    let mut battle = battle(library);
    let id = "pl0903".parse().expect("a valid name");
    let mut borg = library.borgs[&id].clone();
    let shield = borg.projectiles.get_mut("special").expect("a shield");
    shield.health = Some(health);
    let fighter = Spawner::new(library).spawn_borg(&battle, &id, borg);
    let victim = spawn(library, &mut battle, &id);
    let mut duel = Duel::against(battle, fighter, victim, DISTANCE);
    duel.run(1, |_| special());
    duel.run(200, |_| UnitCommand::default());
    assert_eq!(duel.battle.projectiles().len(), 1);
    duel
}

/// Lets the victim of a duel shoot once, and looks at every tick of it.
fn shoot_back(duel: &mut Duel, mut look: impl FnMut(&Battle)) {
    let victim = duel.victim;
    for tick in 0..LONGEST_ATTACK {
        let command = |unit| {
            if unit == victim && tick == 0 {
                shot()
            } else {
                UnitCommand::default()
            }
        };
        duel.battle.advance(command).expect("no script fails");
        look(&duel.battle);
    }
}

#[test]
fn a_shield_that_is_worn_out_flies_into_pieces() {
    for library in libraries() {
        let mut duel = shield_near_a_shooter(library, 1.0);
        let mut pieces = 0;
        shoot_back(&mut duel, |battle| {
            let effects = battle.effects().iter();
            let shards = effects.filter(|effect| effect.id.as_str() == "spell_shards");
            pieces = pieces.max(shards.count());
        });
        assert!(pieces > 0);
    }
}

#[test]
fn a_shield_only_shines_when_it_is_struck() {
    const HEALTH: f32 = 200.0;
    for library in libraries() {
        let mut duel = shield_near_a_shooter(library, HEALTH);
        let (mut left, mut glow) = (HEALTH, 0.0_f32);
        let mut seen = BTreeSet::new();
        shoot_back(&mut duel, |battle| {
            let shield = battle.projectiles().iter().find(|shot| shot.name == "special");
            left = shield.and_then(|shield| shield.health()).unwrap_or_default();
            glow = glow.max(shield.map_or(0.0, |shield| shield.glow(1.0).x));
            seen.extend(battle.effects().iter().map(|effect| effect.id.to_string()));
        });
        assert!(0.0 < left && left < HEALTH, "{left}");
        assert!(glow > 0.0, "{glow}");
        let marks: Vec<_> = seen
            .iter()
            .filter(|name| name.ends_with("spark") || *name == "guard_flash")
            .collect();
        assert!(marks.is_empty(), "{seen:?}");
    }
}

#[test]
fn two_units_change_places() {
    for library in libraries() {
        let mut duel = altered_duel(library, |strike| {
            // The unit that strikes changes places too, at the second level.
            strike.gives.insert("displaced".into(), 1);
            strike.earns.insert("displaced".into(), 2);
        });
        let place = |duel: &Duel, unit| duel.state(unit).position;
        let far = place(&duel, duel.victim);
        assert!(give(&mut duel, shot(), "displaced"));
        duel.run(6, |_| UnitCommand::default());
        let near = (place(&duel, duel.fighter) - far).length();
        assert!(near < DISTANCE / 2.0, "{near}");
    }
}
