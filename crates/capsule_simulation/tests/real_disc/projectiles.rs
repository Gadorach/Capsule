//! What the borgs shoot reaches its target.

use std::sync::Arc;

use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::UnitSpawn;
use capsule_simulation::input::UnitCommand;

use crate::duel::{Duel, attack_every};
use crate::support::{battle, libraries, spawn};

/// Borg that shoots as soon as it is asked to.
const SHOOTER: &str = "pl0000";
/// Name of what it shoots.
const SHOT: &str = "shot";
const DISTANCE: f32 = 1200.0;

/// The usual shooter with a projectile of another borg instead of its own.
fn with_projectile(library: &ContentLibrary, mut shooter: UnitSpawn, owner: &str, name: &str) -> UnitSpawn {
    let owner = &library.borgs[&owner.parse().expect("a valid name")];
    let mut profile = (*shooter.profile).clone();
    let mut shot = owner.projectiles[name].clone();
    (shot.ammunition, shot.with) = (None, Vec::new());
    let swing = owner.swings[&shot.swing].clone();
    for hit in &swing {
        let strike = owner.strikes[&hit.strike].clone();
        profile.borg.strikes.insert(hit.strike.clone(), strike);
    }
    profile.borg.swings.insert(shot.swing.clone(), swing);
    profile.borg.projectiles.insert(SHOT.to_string(), shot);
    shooter.profile = Arc::new(profile);
    shooter
}

#[test]
fn gravity_bends_the_way_of_a_lobbed_object_to_its_target() {
    for library in libraries() {
        for owner in ["pl0100", "pl0105", "pl0601", "pl061f"] {
            let mut ground = battle(library);
            let usual = spawn(library, &mut ground, &SHOOTER.parse().expect("a valid name"));
            let shooter = with_projectile(library, usual, owner, "special");
            let mut duel = Duel::between(ground, shooter, DISTANCE);
            let health = duel.state(duel.victim).health;
            let mut heights = Vec::new();
            duel.run(1, attack_every(1));
            for _ in 0..120 {
                duel.run(1, |_| UnitCommand::default());
                heights.extend(duel.battle.projectiles().iter().map(|shot| shot.position.y));
            }
            let (first_rise, next_rise) = (heights[1] - heights[0], heights[2] - heights[1]);
            assert!(next_rise < first_rise, "{owner}: {heights:?}");
            assert!(duel.state(duel.victim).health < health, "{owner}: {heights:?}");
        }
    }
}
