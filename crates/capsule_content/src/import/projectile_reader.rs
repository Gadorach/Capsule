use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};
use toml::Table;

use super::beam_table::read_beam;
use super::layout::{CarriedReader, LayoutReader, LayoutRequest, OtherProjectile, ShotRecord};
use super::lobbed_table::read_lobbed;
use super::object_table::read_object;
use super::projectile_change::changed;
use super::sequence_names::swing_name;
use super::thrown_table::read_thrown;
use super::trail::TrailReader;
use super::{BorgBindings, ImportError, ProjectileBinding, ProjectileFormat, ProjectileTable, RegionProfile};
use crate::definition::borg::combat::ProjectileDefinition;
use crate::definition::common::DefinitionId;

/// Reads what a borg shoots.
pub(super) struct ProjectileReader<'a> {
    pub(super) executable: &'a DolExecutable,
    pub(super) profile: &'a RegionProfile,
    pub(super) bindings: &'a BorgBindings,
    pub(super) borg: &'a DefinitionId,
    /// Position of the borg in its family.
    pub(super) variant: u32,
}

impl ProjectileReader<'_> {
    /// Every projectile of the borg, by name, with the ones they refer to.
    pub(super) fn read(
        &self,
        shots: &BTreeMap<String, ProjectileBinding>,
    ) -> Result<BTreeMap<String, ProjectileDefinition>, ImportError> {
        let mut projectiles = BTreeMap::new();
        let mut others = Vec::new();
        for (name, binding) in shots {
            // The program takes the ammunition of the attack that shoots.
            let ammunition = binding.ammunition.as_ref().unwrap_or(name);
            let is_known = self.bindings.ammunition.contains_key(ammunition);
            let ammunition = (is_known && !binding.is_free).then(|| ammunition.clone());
            let mut leaders = Vec::new();
            let mut taken = binding.takes.iter();
            let mut places = binding.from.iter();
            for (turn, volley) in binding.volleys.iter().enumerate() {
                let names = |place| projectile_name(name, turn, place);
                let mut shots = Vec::new();
                for &record in volley {
                    let (mut shot, referred) = self.read_shot(
                        (&binding.table, binding.reads.as_deref()),
                        record,
                        &binding.changes,
                    )?;
                    shot.part = places.next().cloned();
                    shot.takes = taken.next().cloned().unwrap_or_default();
                    shot.gives_back = ammunition.clone().filter(|_| binding.gives_back);
                    shots.push(shot);
                    others.extend(referred);
                }
                let followers: Vec<_> = (1..shots.len()).map(names).collect();
                if let Some(leader) = shots.first_mut() {
                    leader.with.splice(0..0, followers);
                    leader.ammunition = ammunition.clone().filter(|_| binding.apart);
                    leader.sound = binding.sound.clone().or_else(|| leader.sound.take());
                    leaders.push(names(0));
                }
                projectiles.extend(
                    shots
                        .into_iter()
                        .enumerate()
                        .map(|(place, shot)| (names(place), shot)),
                );
            }
            if let Some(first) = projectiles.get_mut(name).filter(|_| !binding.apart) {
                first.in_turn = leaders.into_iter().skip(1).collect();
                first.ammunition = ammunition;
                first.first_there = binding.first_there;
                first.is_counted = binding.is_counted;
                first.mirrored.clone_from(&binding.mirrored);
            }
        }
        while let Some(other) = others.pop() {
            if let Entry::Vacant(place) = projectiles.entry(other.name()) {
                let record = ShotRecord::Alone(other.record);
                let (projectile, referred) = self.read_shot((&other.table, None), record, &Table::new())?;
                place.insert(projectile);
                others.extend(referred);
            }
        }
        Ok(projectiles)
    }

    fn read_shot(
        &self,
        (table, reads): (&ProjectileTable, Option<&str>),
        record: ShotRecord,
        changes: &Table,
    ) -> Result<(ProjectileDefinition, Vec<OtherProjectile>), ImportError> {
        match table {
            ProjectileTable::Layout(layout) => self.read_layout((layout, reads), record, changes),
            &ProjectileTable::Format(format) => {
                let table = self.profile.projectile_tables.get(&format);
                let table = *table.ok_or_else(|| ImportError::MissingProjectileTable {
                    borg: self.borg.clone(),
                    format,
                })?;
                let projectile = self.read_record(format, table, record.record())?;
                let projectile = changed(projectile, changes);
                let projectile = projectile.map_err(|source| ImportError::ProjectileChange {
                    borg: self.borg.clone(),
                    source: Box::new(source),
                })?;
                Ok((projectile, Vec::new()))
            }
        }
    }

    fn read_layout(
        &self,
        (layout, table): (&str, Option<&str>),
        record: ShotRecord,
        changes: &Table,
    ) -> Result<(ProjectileDefinition, Vec<OtherProjectile>), ImportError> {
        let reader = LayoutReader {
            executable: self.executable,
            tables: &self.profile.layout_tables,
            layouts: &self.bindings.projectile_layouts,
            scene: &self.bindings.objects.scene,
            carried: CarriedReader::new(self.executable, self.profile, self.bindings),
            variant: self.variant,
        };
        let request = LayoutRequest {
            layout,
            table,
            record,
            changes,
        };
        reader.read(request).map_err(|source| ImportError::Layout {
            borg: self.borg.clone(),
            source: Box::new(source),
        })
    }

    fn read_record(
        &self,
        format: ProjectileFormat,
        table: Address,
        record: u32,
    ) -> Result<ProjectileDefinition, DolExecutableError> {
        let (executable, bindings) = (self.executable, self.bindings);
        match format {
            ProjectileFormat::Thrown => {
                let record = (record, self.variant);
                let thrown = read_thrown(executable, table, record, &bindings.thrown, swing_name)?;
                let reader = TrailReader {
                    executable,
                    tables: &self.profile.trails,
                    bindings: &bindings.trails,
                };
                let trails = bindings.thrown.trails.iter();
                let trails = trails.map(|&record| reader.trail(record));
                let trails = trails.collect::<Result<_, _>>()?;
                Ok(ProjectileDefinition { trails, ..thrown })
            }
            ProjectileFormat::Beam => read_beam(executable, table, record, &bindings.beams, swing_name),
            ProjectileFormat::Object => read_object(executable, table, record, &bindings.objects, swing_name),
            ProjectileFormat::Lobbed => read_lobbed(executable, table, record, &bindings.lobbed, swing_name),
        }
    }
}

/// Name of a projectile in a borg, the first one of the first volley having the name of the shot itself.
fn projectile_name(shot: &str, turn: usize, place: usize) -> String {
    match (turn, place) {
        (0, 0) => shot.to_owned(),
        (0, place) => format!("{shot}_with_{place}"),
        (turn, 0) => format!("{shot}_turn_{turn}"),
        (turn, place) => format!("{shot}_turn_{turn}_with_{place}"),
    }
}
