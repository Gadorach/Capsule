use capsule_disc::executable::DolExecutable;

use super::{ImportedObstacles, ObstacleBindings, ObstaclePart, ObstacleTable, read_list};
use crate::asset::{AssetName, AssetReference, AssetSource};
use crate::definition::common::DefinitionId;
use crate::definition::obstacle::{ObstacleDefinition, ObstacleReturn, PlacedObstacle};
use crate::import::collider::SolidVolumes;
use crate::import::{ImportError, RegionTables};

const POINTER_SIZE: u32 = 4;
/// Lists of files of each stage, one for each time of the day.
const LISTS_OF_STAGE: u32 = 3;
/// Position of the list in its file, before the scenes.
const LIST_ENTRY: usize = 0;
const FIRST_SCENE: usize = 1;

/// Reads what can be broken on the stages of the disc.
pub(in crate::import) struct ObstacleImporter<'a> {
    pub(in crate::import) assets: &'a AssetSource,
    pub(in crate::import) executable: &'a DolExecutable,
    pub(in crate::import) tables: &'a RegionTables,
    pub(in crate::import) bindings: &'a ObstacleBindings,
    /// File with the volumes of the obstacles.
    pub(in crate::import) colliders: &'a [u8],
}

impl ObstacleImporter<'_> {
    /// Everything that can be broken on some stages.
    pub(in crate::import) fn read(&self, stage_count: u32) -> Result<ImportedObstacles, ImportError> {
        let mut imported = ImportedObstacles::default();
        for stage in 0..stage_count {
            // The files are the same at every time of the day.
            let files = self.tables.obstacle_files;
            let files = files.offset(stage * LISTS_OF_STAGE * POINTER_SIZE);
            let Some(files) = self.executable.pointer(files)? else {
                continue;
            };
            let count = self.bindings.lists_of.get(&stage.to_string());
            let lists = (0..*count.unwrap_or(&self.bindings.lists)).map(|list| {
                let number = self.executable.u32(files.offset(list * POINTER_SIZE))?;
                self.read_file(number, &mut imported)
            });
            let lists = lists.collect::<Result<_, _>>()?;
            imported.by_stage.insert(stage, lists);
        }
        Ok(imported)
    }

    /// Reads a file: the obstacles of a stage, and the kinds that are not known yet.
    fn read_file(
        &self,
        number: u32,
        imported: &mut ImportedObstacles,
    ) -> Result<Vec<PlacedObstacle>, ImportError> {
        let entry = self.assets.disc().numbered(number as usize);
        let entry = entry.ok_or(ImportError::MissingFile { number })?;
        let file: AssetName = entry.name.clone().try_into()?;
        let list = self.assets.open_container(&file)?.read(LIST_ENTRY)?;
        let parts = read_list(&list).map_err(|source| ImportError::DamagedObstacles {
            file: file.clone(),
            source,
        })?;
        let mut placed = Vec::new();
        for part in parts.iter().filter(|part| part.piece == self.bindings.piece) {
            let id = obstacle_id(part.kind)?;
            if !imported.definitions.contains_key(&id) {
                let scene = AssetReference::inside(file.clone(), FIRST_SCENE + part.scene);
                imported
                    .definitions
                    .insert(id.clone(), self.definition(part.kind, scene)?);
            }
            let is_base = |base: &&ObstaclePart| {
                base.piece == self.bindings.base && (base.kind, base.number) == (part.kind, part.number)
            };
            let [_, turn, _] = part.rotation;
            placed.push(PlacedObstacle {
                obstacle: id,
                position: part.position,
                base_position: parts.iter().find(is_base).unwrap_or(part).position,
                turn: turn.to_degrees(),
                group: None,
            });
        }
        Ok(placed)
    }

    fn definition(&self, kind: u8, scene: AssetReference) -> Result<ObstacleDefinition, ImportError> {
        let table = ObstacleTable {
            executable: self.executable,
            address: self.tables.obstacles,
        };
        let record = table.record(kind)?;
        let volumes = SolidVolumes::read(self.colliders, record.colliders)
            .map_err(|source| ImportError::DamagedVolumes { source })?;
        let ObstacleBindings {
            piece,
            base,
            return_depth,
            rise_ticks,
            ..
        } = *self.bindings;
        Ok(ObstacleDefinition {
            scene,
            piece,
            base: Some(base),
            shows_both_sides: record.shows_both_sides,
            health: record.health,
            volumes: volumes.solids,
            platforms: volumes.platforms,
            debris: record.debris,
            returns: record.wait_ticks.map(|wait_ticks| ObstacleReturn {
                wait_ticks,
                depth: record.height + return_depth,
                rise_ticks,
            }),
        })
    }
}

fn obstacle_id(kind: u8) -> Result<DefinitionId, ImportError> {
    Ok(format!("obstacle_{kind:02}").parse()?)
}
