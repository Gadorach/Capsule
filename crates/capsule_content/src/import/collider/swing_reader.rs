use std::collections::{BTreeMap, BTreeSet};

use capsule_disc::bytes::OutOfBounds;

use super::SwingSource;
use crate::definition::borg::combat::{
    ProjectileDefinition, StrikeDefinition, SwingHit, SwingShell, SwingSolid,
};
use crate::definition::borg::part::PartDefinition;
use crate::definition::borg::sequence::SequenceDefinition;
use crate::import::sequence_names::joined_swings;
use crate::import::strike_table::StrikeReader;

/// Reads the swings a borg can start.
pub(in crate::import) struct SwingReader<'a> {
    /// Its own swings, then those every borg shares.
    pub(in crate::import) sources: Vec<SwingSource<'a>>,
    pub(in crate::import) strikes: StrikeReader<'a>,
}

/// What is read about the swings of a borg.
#[derive(Default)]
pub(in crate::import) struct BorgSwings {
    /// What they hit with, by their names.
    pub(in crate::import) hits: BTreeMap<String, Vec<SwingHit>>,
    /// What they can be struck on, by their names.
    pub(in crate::import) shells: BTreeMap<String, Vec<SwingShell>>,
    /// What is solid in them, by their names.
    pub(in crate::import) solids: BTreeMap<String, Vec<SwingSolid>>,
    /// What their hits do, by the names of the strikes.
    pub(in crate::import) strikes: BTreeMap<String, StrikeDefinition>,
}

impl SwingReader<'_> {
    /// The swings that a sequence or a projectile starts, or whose volumes a part holds.
    pub(in crate::import) fn read(
        &self,
        sequences: &BTreeMap<String, SequenceDefinition>,
        projectiles: &BTreeMap<String, ProjectileDefinition>,
        parts: &BTreeMap<String, PartDefinition>,
    ) -> Result<BorgSwings, OutOfBounds> {
        let steps = sequences.values().flat_map(|sequence| &sequence.steps);
        let from_steps = steps.filter_map(|step| step.swing.as_deref());
        let from_projectiles = projectiles.values().flat_map(asked_by);
        let from_parts = parts.values().filter_map(|part| part.guard.as_deref());
        let started: BTreeSet<_> = from_steps.chain(from_projectiles).chain(from_parts).collect();
        let joined: BTreeSet<_> = started.iter().copied().flat_map(joined_swings).collect();
        let mut swings = BTreeMap::new();
        for source in &self.sources {
            let found = source.swings(|name| joined.contains(name), self.strikes)?;
            swings.extend(found.into_iter().map(|swing| (swing.name.clone(), swing)));
        }
        let mut read = BorgSwings::default();
        for name in started {
            for swing in joined_swings(name).filter_map(|part| swings.get(part)) {
                read.strikes.extend(swing.strikes.iter().cloned());
                gather(&mut read.shells, name, &swing.shells);
                gather(&mut read.solids, name, &swing.solids);
                // What strikes nothing is a swing too.
                let hits = read.hits.entry(name.to_owned()).or_default();
                hits.extend_from_slice(&swing.hits);
            }
        }
        Ok(read)
    }
}

/// The names a projectile may start a swing by, among which are the texts only its behaviour reads.
fn asked_by(projectile: &ProjectileDefinition) -> impl Iterator<Item = &str> {
    let named = [Some(projectile.swing.as_str()), projectile.later_swing.as_deref()];
    let texts = projectile.extra.values().filter_map(toml::Value::as_str);
    named.into_iter().flatten().chain(texts)
}

/// Adds the volumes of a swing to those another one already has, unless there are none.
fn gather<T: Clone>(swings: &mut BTreeMap<String, Vec<T>>, name: &str, volumes: &[T]) {
    if !volumes.is_empty() {
        let gathered = swings.entry(name.to_owned()).or_default();
        gathered.extend_from_slice(volumes);
    }
}
