use std::collections::BTreeMap;

use capsule_simulation::input::UnitCommand;

use super::{SeatControl, ViewAim};
use crate::input::ControlPorts;

/// Everything the players give the game for one tick.
///
/// Nothing else of the machine the game runs on changes what a battle becomes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TickInputs {
    /// What each player asks for.
    pub controls: ControlPorts,
    /// What the view of each player changes in it, during a battle.
    pub aims: BTreeMap<SeatControl, ViewAim>,
}

impl TickInputs {
    /// What the unit of a player is asked to do.
    pub fn command(&self, control: SeatControl) -> UnitCommand {
        let asked = control.state(&self.controls);
        let aim = self.aims.get(&control).copied().unwrap_or_default();
        UnitCommand {
            stick: asked.stick,
            view: aim.heading,
            jump: asked.jump,
            attack: asked.attack,
            special: asked.special,
            burst: asked.burst,
            next_target: asked.next_target,
            previous_target: asked.previous_target,
            ally_target: asked.ally_target,
            keeps_target: aim.keeps_target,
            exchange: asked.exchange,
            next_reserve: asked.next_reserve,
            previous_reserve: asked.previous_reserve,
        }
    }
}

#[cfg(test)]
mod tests {
    use capsule_simulation::angle::Heading;

    use super::*;

    #[test]
    fn a_player_goes_where_its_own_view_looks() {
        let mut inputs = TickInputs::default();
        inputs.controls.plug(1).expect("a port").attack = true;
        let aim = ViewAim {
            heading: Heading::from_degrees(90.0),
            keeps_target: true,
        };
        inputs.aims.insert(SeatControl::Port(1), aim);
        let command = inputs.command(SeatControl::Port(1));
        assert!(command.attack && command.keeps_target);
        assert_eq!(command.view, aim.heading);
        assert_eq!(inputs.command(SeatControl::Port(0)), UnitCommand::default());
        assert_eq!(inputs.command(SeatControl::Nobody), UnitCommand::default());
    }
}
