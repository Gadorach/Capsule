use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable};

use super::collider::SolidVolumes;
use super::decor_table::DecorTable;
use super::{ImportError, RegionTables, StageBindings};
use crate::asset::{AssetName, AssetReference, AssetSource};
use crate::definition::common::{DefinitionId, LocalisedText};
use crate::definition::obstacle::PlacedObstacle;
use crate::definition::{StageBounds, StageDecor, StageDefinition, StageReturns};

/// Number of stages of the disc.
pub(super) const STAGE_COUNT: u32 = 18;
/// Times of the day a stage can have its own look for.
const TIME_COUNT: u32 = 3;
const EXTENSION: &str = ".pzz";
const NUMBER_SIZE: u32 = 4;
const TEAM_COUNT: u32 = 2;
const PLACE_SIZE: u32 = 12;

/// Reads the stages of the disc.
pub(super) struct StageImporter<'a> {
    pub(super) assets: &'a AssetSource,
    pub(super) executable: &'a DolExecutable,
    pub(super) tables: &'a RegionTables,
    pub(super) bindings: &'a StageBindings,
    /// What stands on the stages, by their number.
    pub(super) obstacles: &'a BTreeMap<u32, Vec<Vec<PlacedObstacle>>>,
    /// File with the volumes of what the stages are made of.
    pub(super) colliders: &'a [u8],
}

impl StageImporter<'_> {
    /// Every stage of the disc.
    pub(super) fn read(&self) -> Result<Vec<(DefinitionId, StageDefinition)>, ImportError> {
        let mut stages = BTreeMap::new();
        for number in 0..STAGE_COUNT {
            let files = (0..TIME_COUNT)
                .map(|time| self.file(number, time))
                .collect::<Result<Vec<_>, _>>()?;
            let ids = files
                .iter()
                .map(|file| file.trim_end_matches(EXTENSION).parse())
                .collect::<Result<Vec<DefinitionId>, _>>()?;
            for (id, file) in ids.iter().zip(&files) {
                stages.insert(id.clone(), self.read_stage(file, number)?);
            }
            if ids.iter().any(|id| *id != ids[0])
                && let Some(stage) = stages.get_mut(&ids[0])
            {
                stage.by_time.clone_from(&ids);
            }
        }
        Ok(stages.into_iter().collect())
    }

    /// Name of the file of a stage at a time of the day.
    fn file(&self, number: u32, time: u32) -> Result<&str, ImportError> {
        let position = (time * STAGE_COUNT + number) * NUMBER_SIZE;
        let number = self.executable.u32(self.tables.stage_files.offset(position))?;
        let entry = self.assets.disc().numbered(number as usize);
        entry
            .map(|entry| entry.name.as_str())
            .ok_or(ImportError::MissingFile { number })
    }

    fn read_stage(&self, file: &str, number: u32) -> Result<StageDefinition, ImportError> {
        let file: AssetName = file.to_owned().try_into()?;
        let entry = |entry| AssetReference::inside(file.clone(), entry);
        let height = |table: Address| self.executable.f32(table.offset(number * NUMBER_SIZE));
        let half_extent = self.bindings.half_extent;
        Ok(StageDefinition {
            name: LocalisedText::default(),
            number: Some(number),
            model: entry(self.bindings.model_entry),
            pieces: self.pieces(number)?,
            sky: (!self.bindings.still_skies.contains(&number)).then_some(self.bindings.sky),
            ground: Some(self.bindings.ground),
            decor: self.decor(number)?,
            floor: entry(self.bindings.floor_entry),
            walls: Some(entry(self.bindings.walls_entry)),
            ceiling: Some(entry(self.bindings.ceiling_entry)),
            bounds: StageBounds {
                minimum: [-half_extent, height(self.tables.stage_floors)?, -half_extent],
                maximum: [half_extent, height(self.tables.stage_ceilings)?, half_extent],
            },
            returns: StageReturns {
                places: self.return_places(number)?,
                ..self
                    .bindings
                    .returns
                    .get(&number.to_string())
                    .cloned()
                    .unwrap_or_default()
            },
            obstacles: self.obstacles.get(&number).cloned().unwrap_or_default(),
            obstacle_turns: None,
            by_time: Vec::new(),
            extra: toml::Table::new(),
        })
    }

    /// The pieces that are shown, the others being leftovers of the model.
    fn pieces(&self, stage: u32) -> Result<Vec<usize>, ImportError> {
        let decor = self.decor_table().pieces(stage)?;
        Ok((0..self.bindings.plain_pieces).chain(decor).collect())
    }

    const fn decor_table(&self) -> DecorTable<'_> {
        DecorTable {
            executable: self.executable,
            pieces: self.tables.stage_decor,
            volumes: self.tables.stage_decor_volumes,
        }
    }

    /// The pieces the cameras see through.
    fn decor(&self, stage: u32) -> Result<Vec<StageDecor>, ImportError> {
        let mut decor = Vec::new();
        for (piece, groups) in self.decor_table().read(stage)? {
            let (mut volumes, mut strikable) = (Vec::new(), Vec::new());
            for group in groups {
                let group = SolidVolumes::read(self.colliders, group);
                let group = group.map_err(|source| ImportError::DamagedVolumes { source })?;
                volumes.extend(group.solids);
                strikable.extend(group.strikable);
            }
            if !volumes.is_empty() {
                decor.push(StageDecor {
                    piece,
                    volumes,
                    strikable,
                });
            }
        }
        Ok(decor)
    }

    /// The places some borgs come back at, by team.
    fn return_places(&self, stage: u32) -> Result<Vec<Vec<[f32; 3]>>, ImportError> {
        let count = self.bindings.return_places;
        (0..TEAM_COUNT)
            .map(|team| {
                let first = (stage * TEAM_COUNT + team) * count;
                let places = (first..first + count).map(|place| {
                    let address = self.tables.stage_returns.offset(place * PLACE_SIZE);
                    Ok(self.executable.vector3(address)?)
                });
                places.collect()
            })
            .collect()
    }
}
