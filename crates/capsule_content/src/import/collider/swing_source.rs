use capsule_disc::bytes::{ByteView, OutOfBounds};

use super::swing_lists::SwingLists;
use crate::definition::borg::combat::{StrikeDefinition, SwingHit, SwingShell, SwingSolid};
use crate::import::sequence_names::{common_strike_name, common_swing_name, strike_name, swing_name};
use crate::import::strike_table::StrikeReader;

/// Swings of the disc, what they do and how they are named.
pub(in crate::import) struct SwingSource<'a> {
    lists: SwingLists<'a>,
    /// The strikes.
    strikes: ByteView<'a>,
    swing_name: fn(usize) -> String,
    strike_name: fn(u16) -> String,
}

/// A swing that has been read, with everything it does.
pub(super) struct ReadSwing {
    pub(super) name: String,
    pub(super) hits: Vec<SwingHit>,
    pub(super) shells: Vec<SwingShell>,
    pub(super) solids: Vec<SwingSolid>,
    /// Its strikes, by name.
    pub(super) strikes: Vec<(String, StrikeDefinition)>,
}

impl<'a> SwingSource<'a> {
    /// The swings of a borg.
    pub(in crate::import) fn of_borg(colliders: &'a [u8], strikes: ByteView<'a>) -> Self {
        Self {
            lists: SwingLists::of_borg(colliders),
            strikes,
            swing_name,
            strike_name,
        }
    }

    /// The swings every borg shares.
    pub(in crate::import) fn shared(colliders: &'a [u8], strikes: ByteView<'a>) -> Self {
        Self {
            lists: SwingLists::shared(colliders),
            strikes,
            swing_name: common_swing_name,
            strike_name: common_strike_name,
        }
    }

    /// The swings that are kept by name.
    ///
    /// The others can be leftovers, whose strikes are after the end of the table.
    pub(super) fn swings(
        &self,
        is_kept: impl Fn(&str) -> bool,
        reader: StrikeReader,
    ) -> Result<Vec<ReadSwing>, OutOfBounds> {
        let names = (0..self.lists.count()).map(|number| (number, (self.swing_name)(number)));
        let kept = names.filter(|(_, name)| is_kept(name));
        kept.map(|(number, name)| self.swing(number, name, reader))
            .collect()
    }

    fn swing(&self, number: usize, name: String, reader: StrikeReader) -> Result<ReadSwing, OutOfBounds> {
        let mut read = ReadSwing {
            name,
            hits: Vec::new(),
            shells: Vec::new(),
            solids: self.lists.solids(number)?,
            strikes: Vec::new(),
        };
        for (strike, hit) in self.lists.hits(number, self.strike_name)? {
            let definition = reader.read(self.strikes, strike)?;
            read.strikes.push((hit.strike.clone(), definition));
            read.hits.push(hit);
        }
        for (strike, shell) in self.lists.shells(number, self.strike_name)? {
            let definition = reader.read(self.strikes, strike)?;
            read.strikes.push((shell.hit.strike.clone(), definition));
            read.shells.push(shell);
        }
        Ok(read)
    }
}
