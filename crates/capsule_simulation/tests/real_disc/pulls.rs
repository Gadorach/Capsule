//! A hole pulls the shots of everybody to it.

use std::collections::BTreeMap;

use capsule_content::definition::borg::BorgDefinition;
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::Projectile;
use capsule_simulation::input::UnitCommand;
use glam::Vec3;
use rayon::prelude::*;

use crate::duel::Duel;
use crate::shooting::{Shot, shooter_of};
use crate::support::{Spawner, battle, libraries};

/// Borgs that make a hole.
const PULLERS: [&str; 2] = ["pl0504", "pl0510"];
/// A borg whose shots go straight on.
const SHOOTER: &str = "pl0903";
/// Behaviours of what another unit cannot shoot: its own unit counts them, or opens to let them out.
const TIED: [&str; 2] = ["garrison_fighter", "launched_fighter"];
/// Behaviours of what is there as long as its unit wants it to be, a hole or not.
const KEPT: [&str; 2] = ["laid_wire", "puppet"];
/// Name of the hole in the borgs that make it.
const HOLE: &str = "special_charged";
/// What they shoot with the same button before the hole, which would push the other unit away.
const RAY: &str = "special";
/// Distance between the two units.
const DISTANCE: f32 = 3000.0;
/// Ticks that are enough to gather a special attack once the one that starts with the button is over.
const CHARGE_TICKS: u32 = 960;
/// Ticks after which the hole is as large as it can be.
const GROWN_TICKS: u32 = 240;
/// Ticks a shot takes at most to reach the hole.
const LONGEST_FLIGHT: u32 = 200;
/// Distance from the hole at which a shot, which goes far in a tick, can be for the last time.
const NEAR: f32 = 500.0;
/// Specks the hole can draw in at the same time.
const MOST_SPECKS: usize = 100;
/// Ticks after which nothing is left of the hole.
const LONGEST_LIFE: u32 = 700;
/// Ticks after which nothing is left of what it pulls.
const PULLED_LIFE: u32 = 400;

/// The place of the first projectile that has a name, or has not.
fn place(duel: &Duel, is_wanted: impl Fn(&Projectile) -> bool) -> Option<Vec3> {
    let mut shots = duel.battle.projectiles().iter();
    shots.find(|shot| is_wanted(shot)).map(|shot| shot.position)
}

/// A borg that has made a hole, in front of another one that has not shot yet.
fn hole(library: &ContentLibrary, puller: &str, shooter: BorgDefinition) -> Duel {
    let battle = battle(library);
    let mut spawner = Spawner::new(library);
    let id = puller.parse().expect("a valid name");
    let mut puller = library.borgs[&id].clone();
    puller.projectiles.remove(RAY);
    let puller = spawner.spawn_borg(&battle, &id, puller);
    let shooter = spawner.spawn_borg(&battle, &SHOOTER.parse().expect("a valid name"), shooter);
    let mut duel = Duel::against(battle, puller, shooter, DISTANCE);
    duel.run(CHARGE_TICKS, |_| UnitCommand {
        special: true,
        ..UnitCommand::default()
    });
    duel.run(GROWN_TICKS, |_| UnitCommand::default());
    duel
}

/// Runs a battle for a tick, in which the unit in front of the hole shoots or does nothing.
fn advance(duel: &mut Duel, shoots: bool) {
    let shooter = duel.victim;
    let command = |unit| UnitCommand {
        attack: shoots && unit == shooter,
        ..UnitCommand::default()
    };
    duel.battle.advance(command).expect("no script fails");
}

/// Something of each kind that a hole pulls, with the kind.
fn pulled_shots(library: &ContentLibrary) -> BTreeMap<String, (String, String)> {
    let shots = library.borgs.iter().flat_map(|(borg, definition)| {
        let pulled = definition.projectiles.iter().filter(|(_, shot)| shot.is_pulled);
        pulled.filter_map(move |(name, shot)| {
            let kind = shot.behaviour.as_ref()?.to_string();
            let kind = Some(kind).filter(|kind| !TIED.contains(&kind.as_str()))?;
            Some((kind, (borg.to_string(), name.clone())))
        })
    });
    // The first one of each kind stays.
    shots.collect::<Vec<_>>().into_iter().rev().collect()
}

/// Whether a shot is seen, then whether it is still there long after, in front of a hole.
fn lasts(library: &ContentLibrary, shot: Shot<'_>) -> (bool, bool) {
    let mut duel = hole(library, PULLERS[0], shooter_of(library, shot));
    let shooter = duel.victim;
    let mut is_seen = false;
    let mut is_there = false;
    for tick in 0..PULLED_LIFE {
        advance(&mut duel, tick == 0);
        let mut shots = duel.battle.projectiles().iter();
        is_there = shots.any(|shot| shot.owner == shooter);
        is_seen |= is_there;
    }
    (is_seen, is_there)
}

#[test]
fn everything_a_hole_pulls_comes_to_an_end() {
    for library in libraries() {
        let shots = pulled_shots(library);
        let results = shots.par_iter().map(|(kind, (borg, name))| {
            let expected = (true, KEPT.contains(&kind.as_str()));
            (kind, lasts(library, Shot(borg, name)), expected)
        });
        let wrong: Vec<_> = results.filter(|(_, lasts, expected)| lasts != expected).collect();
        assert!(wrong.is_empty(), "{wrong:?}");
    }
}

#[test]
fn a_hole_swallows_the_shots_of_everybody() {
    for library in libraries() {
        for borg in PULLERS {
            let shooter = library.borgs[&SHOOTER.parse().expect("a valid name")].clone();
            let mut duel = hole(library, borg, shooter);
            let hole = place(&duel, |shot| shot.name == HOLE).expect("a hole");
            let shots = duel.battle.projectiles().iter();
            let specks = shots.filter(|shot| shot.name != HOLE).count();
            assert!((1..=MOST_SPECKS).contains(&specks), "{borg} {specks}");
            let mut last = None;
            for tick in 0..LONGEST_FLIGHT {
                advance(&mut duel, tick == 0);
                let shooter = duel.victim;
                last = place(&duel, |shot| shot.owner == shooter).or(last);
            }
            let distance = last.expect("a shot").distance(hole);
            assert!(distance < NEAR, "{borg} {distance}");
            assert!(place(&duel, |shot| shot.owner == duel.victim).is_none(), "{borg}");
            duel.run(LONGEST_LIFE, |_| UnitCommand::default());
            assert!(duel.battle.projectiles().is_empty(), "{borg}");
        }
    }
}
