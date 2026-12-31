use capsule_content::definition::TableDefinition;
use capsule_content::definition::rumble::RumbleDefinition;
use capsule_content::library::ContentLibrary;
use capsule_screen::input::{PORT_COUNT, RumbleOrder};

use super::port_rumble::PortRumble;

/// Table of the patterns.
const TABLE: &str = "rumble";

/// Makes the controllers of the players vibrate as they are asked to.
#[derive(Debug, Clone, Default)]
pub struct RumblePlayer {
    definition: RumbleDefinition,
    ports: [PortRumble; PORT_COUNT],
    /// The controllers whose players want none of it.
    still: [bool; PORT_COUNT],
}

impl RumblePlayer {
    /// Knows the patterns of the game, or none when it has none.
    ///
    /// # Errors
    /// Fails when the table of the patterns has something else in it.
    pub fn new(library: &ContentLibrary) -> Result<Self, toml::de::Error> {
        let mut tables = library.free_tables.iter();
        let table = tables.find(|(id, _)| id.as_str() == TABLE);
        let definition = table.map(|(_, table)| definition(table)).transpose()?;
        Ok(Self {
            definition: definition.unwrap_or_default(),
            ..Self::default()
        })
    }

    /// The same patterns for a game where the first player of this one has another controller, those of other computers never vibrating here.
    pub fn moved_to(&self, port: usize) -> Self {
        let mut still = [true; PORT_COUNT];
        if let (Some(moved), Some(is_still)) = (still.get_mut(port), self.still.first()) {
            *moved = *is_still;
        }
        Self {
            definition: self.definition.clone(),
            still,
            ..Self::default()
        }
    }

    /// Does what is asked for; an unknown controller or an unknown pattern does nothing.
    pub fn obey(&mut self, order: RumbleOrder) {
        match order {
            RumbleOrder::Start { port, pattern } => {
                let is_still = self.still.get(port).copied().unwrap_or_default();
                let pattern = self.definition.rows.get(pattern).filter(|_| !is_still);
                if let Some((port, pattern)) = self.ports.get_mut(port).zip(pattern) {
                    port.start(pattern);
                }
            }
            RumbleOrder::Allow { port, is_allowed } => {
                if let Some(is_still) = self.still.get_mut(port) {
                    *is_still = !is_allowed;
                }
            }
            RumbleOrder::Stop => self.stop(),
        }
    }

    /// Stops every controller.
    pub fn stop(&mut self) {
        self.ports.iter_mut().for_each(PortRumble::stop);
    }

    /// Goes on for one tick.
    pub fn advance(&mut self) {
        for port in &mut self.ports {
            port.advance(&self.definition);
        }
    }

    /// The controllers that vibrate.
    pub fn shaken(&self) -> [bool; PORT_COUNT] {
        self.ports.each_ref().map(PortRumble::shakes)
    }
}

fn definition(table: &TableDefinition) -> Result<RumbleDefinition, toml::de::Error> {
    let mut fields = table.values.clone();
    let rows = table.rows.iter().cloned().map(toml::Value::Table);
    fields.insert("rows".to_owned(), toml::Value::Array(rows.collect()));
    fields.try_into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player() -> RumblePlayer {
        let table = toml::from_str(
            "longest_ticks = 120\nrest_ticks = 60\nrows = [{ steps = [{ shakes = true, ticks = 3 }] }]",
        );
        RumblePlayer {
            definition: definition(&table.expect("a table")).expect("patterns"),
            ..RumblePlayer::default()
        }
    }

    /// The controllers that vibrate.
    fn shaken(player: &RumblePlayer) -> Vec<usize> {
        let shaken = player.shaken().into_iter().enumerate();
        shaken
            .filter_map(|(port, is_shaken)| is_shaken.then_some(port))
            .collect()
    }

    #[test]
    fn each_controller_vibrates_on_its_own() {
        let mut player = player();
        player.obey(RumbleOrder::Start { port: 1, pattern: 0 });
        player.obey(RumbleOrder::Start { port: 2, pattern: 7 });
        player.obey(RumbleOrder::Start {
            port: PORT_COUNT,
            pattern: 0,
        });
        player.advance();
        assert_eq!(shaken(&player), [1]);
        player.obey(RumbleOrder::Stop);
        assert_eq!(player.shaken(), [false; PORT_COUNT]);
    }

    #[test]
    fn only_the_controller_of_this_computer_vibrates() {
        let mut moved = player().moved_to(1);
        for port in 0..PORT_COUNT {
            moved.obey(RumbleOrder::Start { port, pattern: 0 });
        }
        moved.advance();
        assert_eq!(shaken(&moved), [1]);
        let mut still = player();
        still.obey(RumbleOrder::Allow {
            port: 0,
            is_allowed: false,
        });
        let mut moved = still.moved_to(1);
        moved.obey(RumbleOrder::Start { port: 1, pattern: 0 });
        moved.advance();
        assert_eq!(moved.shaken(), [false; PORT_COUNT]);
    }

    #[test]
    fn a_player_can_refuse() {
        let mut player = player();
        let port = 0;
        player.obey(RumbleOrder::Allow {
            port,
            is_allowed: false,
        });
        player.obey(RumbleOrder::Start { port, pattern: 0 });
        player.advance();
        assert!(!player.shaken()[port]);
        player.obey(RumbleOrder::Allow {
            port,
            is_allowed: true,
        });
        player.obey(RumbleOrder::Start { port, pattern: 0 });
        player.advance();
        assert!(player.shaken()[port]);
    }
}
