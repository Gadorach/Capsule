//! Two borgs in front of each other.

use std::collections::BTreeSet;

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::{Battle, UnitSpawn};
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::{UnitId, UnitState};
use glam::Vec3;

use crate::support::{Spawner, battle};

/// Ticks before the units stand on the floor.
const LANDING_TICKS: u32 = 120;
/// Ticks ammunition takes to come back when nothing must come back during a duel.
const ENDLESS_RELOAD: u32 = 100_000;
/// Longest time a borg takes to have all its ammunition.
const LONGEST_RELOAD: u32 = 1800;

/// A borg, and another one in front of it that does nothing.
pub(crate) struct Duel {
    pub(crate) battle: Battle,
    pub(crate) fighter: UnitId,
    pub(crate) victim: UnitId,
    pub(crate) victim_actions: BTreeSet<String>,
    /// What has been seen besides them.
    pub(crate) effects: BTreeSet<String>,
}

impl Duel {
    /// Identical starting positions and inputs for comparing the script and
    /// the native readers, including projectiles that follow live joints.
    pub(crate) fn scripted_and_native(
        library: &ContentLibrary,
        borg: &DefinitionId,
        distance: f32,
    ) -> [Self; 2] {
        let mut rules =
            capsule_simulation::battle::BattleRules::compile(library, library.rules.keys().next().unwrap())
                .unwrap();
        assert!(rules.optimize_unit_updates());
        let reference = battle(library);
        let native = Battle::new(rules, reference.arena().clone());
        [reference, native].map(|mut battle| {
            let fighter = crate::support::spawn(library, &mut battle, borg);
            Self::between(battle, fighter, distance)
        })
    }

    pub(crate) fn new(library: &ContentLibrary, borg: &DefinitionId, distance: f32) -> Self {
        Self::with(&mut Spawner::new(library), borg, distance)
    }

    /// The same with what has already been read.
    pub(crate) fn with(spawner: &mut Spawner, borg: &DefinitionId, distance: f32) -> Self {
        let mut battle = spawner.battle();
        let fighter = spawner.spawn(&mut battle, borg);
        Self::between(battle, fighter, distance)
    }

    /// A borg that has nothing left of an ammunition, in front of the same one.
    pub(crate) fn without(
        library: &ContentLibrary,
        borg: &DefinitionId,
        ammunition: &str,
        distance: f32,
    ) -> Self {
        let mut empty = library.borgs[borg].clone();
        let left = empty.ammunition.get_mut(ammunition);
        let left = left.expect("a number of shots");
        (left.initial, left.reload_ticks) = (0, ENDLESS_RELOAD);
        empty.ammunition_levels.clear();
        let battle = battle(library);
        let fighter = Spawner::new(library).spawn_borg(&battle, borg, empty);
        Self::between(battle, fighter, distance)
    }

    /// A borg that has all its ammunition, in front of the same one that nothing touches.
    pub(crate) fn untouched(library: &ContentLibrary, borg: &DefinitionId, distance: f32) -> Self {
        Self::untouched_at(library, borg, Vec3::Z * distance)
    }

    /// A borg that has all its ammunition, and at the end of `way` from it the same one that nothing touches.
    pub(crate) fn untouched_at(library: &ContentLibrary, borg: &DefinitionId, way: Vec3) -> Self {
        let mut spawner = Spawner::new(library);
        let mut battle = spawner.battle();
        let fighter = spawner.spawn(&mut battle, borg);
        let mut ghost = library.borgs[borg].clone();
        ghost.hurt_volumes.clear();
        ghost.push_volumes.clear();
        for part in ghost.parts.values_mut() {
            part.guard = None;
        }
        let victim = spawner.spawn_borg(&battle, borg, ghost);
        let mut duel = Self::facing(battle, fighter, victim, way);
        duel.load();
        duel
    }

    /// A unit, and the same one in front of it that does nothing.
    pub(crate) fn between(battle: Battle, fighter: UnitSpawn, distance: f32) -> Self {
        let victim = fighter.clone();
        Self::against(battle, fighter, victim, distance)
    }

    /// A unit, and another one in front of it that does nothing.
    pub(crate) fn against(battle: Battle, fighter: UnitSpawn, victim: UnitSpawn, distance: f32) -> Self {
        Self::facing(battle, fighter, victim, Vec3::Z * distance)
    }

    /// A unit, and at the end of `way` from it another one that does nothing.
    fn facing(mut battle: Battle, fighter: UnitSpawn, mut victim: UnitSpawn, way: Vec3) -> Self {
        victim.team = 1;
        victim.position += way;
        let fighter = battle.spawn(fighter).expect("a borg that starts");
        let victim = battle.spawn(victim).expect("a borg that starts");
        let mut duel = Self {
            battle,
            fighter,
            victim,
            victim_actions: BTreeSet::new(),
            effects: BTreeSet::new(),
        };
        duel.run(LANDING_TICKS, |_| UnitCommand::default());
        duel
    }

    /// Waits until the fighter has all its ammunition, as some borgs start without any.
    pub(crate) fn load(&mut self) {
        for _ in 0..LONGEST_RELOAD {
            let unit = self.battle.unit(self.fighter).expect("the unit");
            let left = &unit.state().ammunition;
            let mut borg = unit.profile().borg.ammunition.iter();
            if borg.all(|(name, ammunition)| left[name].count >= ammunition.maximum) {
                break;
            }
            self.run(1, |_| UnitCommand::default());
        }
    }

    pub(crate) fn run(&mut self, ticks: u32, command: impl Fn(u32) -> UnitCommand) {
        for tick in 0..ticks {
            let fighter = self.fighter;
            let command = command(tick);
            let command = |unit| {
                if unit == fighter {
                    command
                } else {
                    UnitCommand::default()
                }
            };
            self.battle.advance(command).expect("no script fails");
            let action = self.state(self.victim).body.action.to_string();
            self.victim_actions.insert(action);
            let effects = self.battle.effects().iter();
            self.effects.extend(effects.map(|effect| effect.id.to_string()));
        }
    }

    pub(crate) fn state(&self, unit: UnitId) -> &UnitState {
        self.battle.unit(unit).expect("the unit").state()
    }
}

/// Presses the attack button every so many ticks.
pub(crate) fn attack_every(ticks: u32) -> impl Fn(u32) -> UnitCommand {
    move |tick| UnitCommand {
        attack: tick % ticks == 0,
        ..UnitCommand::default()
    }
}
