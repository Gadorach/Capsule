//! A unit that shoots what another borg shoots.

use capsule_content::definition::borg::BorgDefinition;
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::Projectile;
use capsule_simulation::input::UnitCommand;

use crate::duel::{Duel, attack_every};
use crate::support::{Spawner, battle};

/// Borg that shoots as soon as it is asked to.
pub(crate) const SHOOTER: &str = "pl0000";
/// Name of what it shoots.
pub(crate) const SHOT: &str = "shot";
/// Longer than anything that is shot lasts.
pub(crate) const LONGEST_TICKS: u32 = 700;

/// Something a borg shoots, by the name of the borg and its own name.
#[derive(Clone, Copy)]
pub(crate) struct Shot<'a>(pub(crate) &'a str, pub(crate) &'a str);

/// The usual shooter with what another borg shoots, which it aims as its own shot however close its target is.
pub(crate) fn shooter_of(library: &ContentLibrary, Shot(owner, name): Shot<'_>) -> BorgDefinition {
    let mut shooter = library.borgs[&SHOOTER.parse().expect("a valid name")].clone();
    let own = shooter.projectiles[SHOT].clone();
    let owner = library.borgs[&owner.parse().expect("a valid name")].clone();
    let shot = owner.projectiles[name].clone();
    shooter.strikes.extend(owner.strikes);
    shooter.swings.extend(owner.swings);
    shooter.shells.extend(owner.shells);
    shooter.solids.extend(owner.solids);
    shooter.projectiles.extend(owner.projectiles);
    shooter.projectiles.insert(SHOT.to_owned(), shot);
    let shot = shooter.projectiles.get_mut(SHOT).expect("a shot");
    shot.ammunition = None;
    shot.joint = own.joint;
    shot.offset = own.offset;
    shot.axis = own.axis;
    shot.aim_angle = own.aim_angle;
    shooter.ranges.near = 0.0;
    shooter
}

/// The usual shooter with a shot, and another unit in front of it that does nothing.
pub(crate) fn range(library: &ContentLibrary, shot: Shot<'_>, distance: f32) -> Duel {
    let ground = battle(library);
    let id = SHOOTER.parse().expect("a valid name");
    let shooter = Spawner::new(library).spawn_borg(&ground, &id, shooter_of(library, shot));
    Duel::between(ground, shooter, distance)
}

/// The usual shooter with a shot that leaves alone, and another unit in front of it that does nothing and pushes nothing
/// away.
pub(crate) fn soft_range(library: &ContentLibrary, shot: Shot<'_>, distance: f32) -> Duel {
    let ground = battle(library);
    let id = SHOOTER.parse().expect("a valid name");
    let mut spawner = Spawner::new(library);
    let mut borg = shooter_of(library, shot);
    borg.projectiles.get_mut(SHOT).expect("a shot").with.clear();
    let shooter = spawner.spawn_borg(&ground, &id, borg.clone());
    borg.solids.clear();
    borg.push_volumes.clear();
    let victim = spawner.spawn_borg(&ground, &id, borg);
    Duel::against(ground, shooter, victim, distance)
}

/// Shoots once, and gives the health the victim loses and the projectiles there are at each tick.
pub(crate) fn shoot(library: &ContentLibrary, shot: Shot<'_>, distance: f32) -> (f32, Vec<Vec<Projectile>>) {
    shoot_once(range(library, shot, distance))
}

/// Shoots once in a duel, and gives the health the victim loses and the projectiles there are at each tick.
pub(crate) fn shoot_once(mut duel: Duel) -> (f32, Vec<Vec<Projectile>>) {
    let health = duel.state(duel.victim).health;
    duel.run(1, attack_every(1));
    let mut ticks = Vec::new();
    while ticks.len() < LONGEST_TICKS as usize {
        duel.run(1, |_| UnitCommand::default());
        ticks.push(duel.battle.projectiles().to_vec());
    }
    (health - duel.state(duel.victim).health, ticks)
}
