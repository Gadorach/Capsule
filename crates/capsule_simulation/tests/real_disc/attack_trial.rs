use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;

use crate::attack_start::AttackStart;
use crate::duel::Duel;
use crate::support::{battle, spawn};

/// Ticks an attack takes at most.
const LONGEST_ATTACK: u32 = 240;

/// A borg that presses a button once in front of another one that does nothing.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AttackTrial<'a> {
    pub(crate) borg: &'a str,
    pub(crate) victim: &'a str,
    pub(crate) distance: f32,
    pub(crate) start: AttackStart,
    pub(crate) button: UnitCommand,
}

/// What the victim has gone through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AttackResult {
    /// Health it has lost.
    pub(crate) damage: f32,
    /// Hits it has received.
    pub(crate) hits: usize,
}

impl AttackTrial<'_> {
    pub(crate) fn run(&self, library: &ContentLibrary) -> AttackResult {
        let mut battle = battle(library);
        let [fighter, victim] = [self.borg, self.victim]
            .map(|id| spawn(library, &mut battle, &id.parse().expect("a valid name")));
        let mut duel = Duel::against(battle, fighter, victim, self.distance);
        let fighter = duel.fighter;
        self.start.reach(&mut duel);
        let view = duel.state(fighter).facing;
        let pressed = UnitCommand { view, ..self.button };
        let released = UnitCommand {
            view,
            ..UnitCommand::default()
        };
        let mut hits = 0;
        // A victim that is defeated comes back with all its health.
        let mut damage = 0.0;
        for tick in 0..LONGEST_ATTACK {
            let health = duel.state(duel.victim).health;
            duel.run(1, |_| if tick == 0 { pressed } else { released });
            damage += (health - duel.state(duel.victim).health).max(0.0);
            hits += duel
                .battle
                .hits()
                .iter()
                .filter(|hit| hit.victim == Some(duel.victim))
                .count();
        }
        AttackResult { damage, hits }
    }
}
