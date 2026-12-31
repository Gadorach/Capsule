use capsule_screen::input::{PORT_COUNT, ScreenPorts};

use super::ControlState;

/// What each player asks for at one moment, a missing controller being nothing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ControlPorts([Option<ControlState>; PORT_COUNT]);

impl ControlPorts {
    /// What a player asks for.
    pub fn port(&self, port: usize) -> ControlState {
        self.0.get(port).copied().flatten().unwrap_or_default()
    }

    /// Whether a player has a controller.
    pub fn is_there(&self, port: usize) -> bool {
        self.0.get(port).is_some_and(Option::is_some)
    }

    /// What a player asks for, the controller being there from now on.
    pub fn plug(&mut self, port: usize) -> Option<&mut ControlState> {
        let port = self.0.get_mut(port)?;
        Some(port.get_or_insert_default())
    }

    /// Adds the controllers another moment has, asking for nothing.
    pub fn plug_those_of(&mut self, other: &Self) {
        for (port, other) in self.0.iter_mut().zip(&other.0) {
            if other.is_some() {
                port.get_or_insert_default();
            }
        }
    }

    /// What all the players ask for, as if they were only one.
    pub fn together(&self) -> ControlState {
        let ports = self.0.into_iter().flatten();
        ports.fold(ControlState::default(), ControlState::or)
    }

    /// What is asked of a screen.
    pub fn screen_ports(&self) -> ScreenPorts {
        ScreenPorts::new(self.0.map(|port| port.map(|state| state.screen_input())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_player_asks_for_something_else() {
        let mut ports = ControlPorts::default();
        ports.plug(1).expect("a port").jump = true;
        ports.plug(2).expect("a port").attack = true;
        assert!(ports.plug(PORT_COUNT).is_none());
        assert!(ports.port(1).jump && !ports.port(1).attack && !ports.port(0).jump);
        let together = ports.together();
        assert!(together.jump && together.attack);
        assert!(ports.screen_ports().port(0).is_none() && ports.screen_ports().port(1).is_some());

        let mut others = ControlPorts::default();
        others.plug_those_of(&ports);
        assert!(others.screen_ports().port(2).is_some() && !others.port(2).attack);
    }
}
