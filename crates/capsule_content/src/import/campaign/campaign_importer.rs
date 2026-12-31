use capsule_disc::executable::{Address, DolExecutable};

use super::battle_reader::BattleReader;
use super::code_reader::CodeReader;
use super::dialogue_reader::DialogueReader;
use super::identifiers::{borg_id, commander_id, event_id, group_id, mission_id, stage_id};
use super::list_reader::ListReader;
use super::number_list::read_borgs;
use super::recipe_reader::RecipeReader;
use super::{CampaignBindings, CampaignTables};
use crate::definition::campaign::{
    CommanderDefinition, Condition, EventDefinition, MissionDefinition, StoryStep,
};
use crate::definition::common::DefinitionId;
use crate::definition::{GroupDefinition, LetterColour, PaletteDefinition, TableDefinition};
use crate::import::ImportError;
use crate::import::borg_names::BorgNames;
use crate::import::name_table::read_label;
use crate::import::record::TableReader;

const MISSION_SIZE: u32 = 0x1c;
const MISSION_DESCRIPTION: u32 = 0x00;
/// Position of the stage in the description.
const MISSION_STAGE: u32 = 0x01;
/// Position of the number of the dialogue in the description.
const MISSION_DIALOGUE: u32 = 0x0c;
const MISSION_ALLY_SQUAD: u32 = 0x04;
const MISSION_UNLOCK: u32 = 0x08;
const MISSION_UNLIST: u32 = 0x0c;
const MISSION_BEFORE: u32 = 0x10;
const MISSION_AFTER_WIN: u32 = 0x14;
const MISSION_AFTER_LOSS: u32 = 0x18;
/// Field that receives the borgs the ally always has.
const ALLY_SQUAD: &str = "ally_squad";

const EVENT_SIZE: u32 = 0x0c;
const EVENT_UNLOCK: u32 = 0x00;
const EVENT_MARK: u32 = 0x04;
const EVENT_STEPS: u32 = 0x08;

/// Table that receives what the borgs are made from.
const RECIPES: &str = "borg_recipes";
/// Table that receives the list the player knows the borgs by.
const LIST: &str = "borg_list";

/// Field that receives what happens in a step of a lesson.
const ACT: &str = "act";

/// Borg that comes instead of one of an empty group.
const SPARE_BORG: u16 = 0x0008;

const COLOUR_SIZE: u32 = 8;
const OUTLINE: u32 = 4;
const CHANNEL_MAXIMUM: f32 = 255.0;

/// Reads the campaign of the disc.
pub(crate) struct CampaignImporter<'a> {
    pub(crate) executable: &'a DolExecutable,
    pub(crate) tables: &'a CampaignTables,
    pub(crate) bindings: &'a CampaignBindings,
    pub(crate) borg_names: &'a BorgNames,
    /// Number of borgs in each family.
    pub(crate) variant_counts: Address,
    /// Number of families of borgs.
    pub(crate) family_count: u32,
}

type Named<T> = Vec<(DefinitionId, T)>;

impl CampaignImporter<'_> {
    /// Every mission.
    pub(crate) fn missions(&self) -> Result<Named<MissionDefinition>, ImportError> {
        let battles = BattleReader {
            executable: self.executable,
            tables: self.tables,
            borg_names: self.borg_names,
        };
        let dialogues = self.dialogues();
        let mut missions = Vec::new();
        for number in 1.. {
            let record = self.tables.missions.offset(number * MISSION_SIZE);
            let Some(description) = self.executable.pointer(record.offset(MISSION_DESCRIPTION))? else {
                break;
            };
            let mut values = self.bindings.mission.read(self.executable, description)?;
            if let Some(squad) = self.executable.pointer(record.offset(MISSION_ALLY_SQUAD))? {
                let borgs = read_borgs(self.executable, self.borg_names, squad)?;
                let borgs = borgs.iter().map(|borg| borg.as_str().into()).collect();
                values.insert(ALLY_SQUAD.to_owned(), toml::Value::Array(borgs));
            }
            let steps = |at| self.steps(record.offset(at));
            let conditions = |at| self.conditions(record.offset(at));
            let stage = stage_id(self.executable.u8(description.offset(MISSION_STAGE))?)?;
            let dialogue = self.executable.u8(description.offset(MISSION_DIALOGUE))?;
            let mission = MissionDefinition {
                unlock: conditions(MISSION_UNLOCK)?,
                unlist: conditions(MISSION_UNLIST)?,
                before: steps(MISSION_BEFORE)?,
                after_win: steps(MISSION_AFTER_WIN)?,
                after_loss: steps(MISSION_AFTER_LOSS)?,
                dialogue: dialogues.read(dialogue.into())?,
                battle: battles.read(number, stage)?,
                values,
            };
            missions.push((mission_id(number)?, mission));
        }
        Ok(missions)
    }

    /// Every scene that needs no battle.
    pub(crate) fn events(&self) -> Result<Named<EventDefinition>, ImportError> {
        let mut events = Vec::new();
        for number in 1.. {
            let record = self.tables.events.offset(number * EVENT_SIZE);
            if self.executable.pointer(record.offset(EVENT_UNLOCK))?.is_none() {
                break;
            }
            let mark = self.executable.pointer(record.offset(EVENT_MARK))?;
            let values = mark.map(|mark| self.bindings.event_mark.read(self.executable, mark));
            let event = EventDefinition {
                unlock: self.conditions(record.offset(EVENT_UNLOCK))?,
                steps: self.steps(record.offset(EVENT_STEPS))?,
                values: values.transpose()?.unwrap_or_default(),
            };
            events.push((event_id(number)?, event));
        }
        Ok(events)
    }

    /// Every commander.
    pub(crate) fn commanders(&self) -> Result<Named<CommanderDefinition>, ImportError> {
        (0..self.bindings.commander_count)
            .map(|number| {
                let commander = CommanderDefinition {
                    name: read_label(self.executable, &self.tables.commander_names, number)?,
                    squads: self.squads(number)?,
                    number: Some(i64::from(number)),
                    ..CommanderDefinition::default()
                };
                Ok((commander_id(number)?, commander))
            })
            .collect()
    }

    /// The borgs of a commander, from the first moments of the campaign to the last ones.
    fn squads(&self, commander: u32) -> Result<Vec<Vec<DefinitionId>>, ImportError> {
        let mut squads = Vec::new();
        let Some(lists) = self.executable.table_pointer(self.tables.squads, commander)? else {
            return Ok(squads);
        };
        for moment in 0.. {
            let Some(list) = self.executable.table_pointer(lists, moment)? else {
                break;
            };
            squads.push(read_borgs(self.executable, self.borg_names, list)?);
        }
        Ok(squads)
    }

    /// Every group of borgs.
    pub(crate) fn groups(&self) -> Result<Named<GroupDefinition>, ImportError> {
        (0..self.bindings.group_count)
            .map(|number| {
                let list = self.executable.table_pointer(self.tables.groups, number)?;
                let mut borgs = list.map_or(Ok(Vec::new()), |list| {
                    read_borgs(self.executable, self.borg_names, list)
                })?;
                if borgs.is_empty() {
                    borgs.push(borg_id(SPARE_BORG)?);
                }
                Ok((group_id(number)?, GroupDefinition { borgs }))
            })
            .collect()
    }

    /// The colours of the letters.
    pub(crate) fn palette(&self) -> Result<Named<PaletteDefinition>, ImportError> {
        let channels = |address: Address| -> Result<[f32; 3], ImportError> {
            let mut colour = [0.0; 3];
            for (at, channel) in (0..).zip(&mut colour) {
                *channel = f32::from(self.executable.u8(address.offset(at))?) / CHANNEL_MAXIMUM;
            }
            Ok(colour)
        };
        let colours = (0..self.bindings.colour_count).map(|position| {
            let record = self.tables.letter_colours.offset(position * COLOUR_SIZE);
            Ok(LetterColour {
                inside: channels(record)?,
                outline: channels(record.offset(OUTLINE))?,
            })
        });
        let palette = PaletteDefinition {
            colours: colours.collect::<Result<_, ImportError>>()?,
        };
        Ok(vec![(self.bindings.palette.clone(), palette)])
    }

    /// The tables only the scripts understand, leaving out those the disc has not.
    pub(crate) fn free_tables(&self) -> Result<Named<TableDefinition>, ImportError> {
        let reader = TableReader {
            executable: self.executable,
            bindings: &self.bindings.tables,
            addresses: &self.tables.others,
        };
        reader.read()
    }

    /// What each borg the player gathers is made from.
    pub(crate) fn recipes(&self) -> Result<Named<TableDefinition>, ImportError> {
        let reader = RecipeReader {
            executable: self.executable,
            recipes: self.tables.recipes,
            borg_places: self.tables.borg_places,
        };
        Ok(vec![(RECIPES.parse()?, reader.read()?)])
    }

    /// The list the player knows the borgs by.
    pub(crate) fn borg_list(&self) -> Result<Named<TableDefinition>, ImportError> {
        let reader = ListReader {
            executable: self.executable,
            places: self.tables.borg_places,
            variant_counts: self.variant_counts,
            family_count: self.family_count,
        };
        Ok(vec![(LIST.parse()?, reader.read()?)])
    }

    /// What is taught outside the missions, a row for each step.
    pub(crate) fn lessons(&self) -> Result<Named<TableDefinition>, ImportError> {
        let dialogues = self.dialogues();
        let lessons = self.bindings.lessons.iter();
        lessons
            .map(|(name, number)| {
                let rows = dialogues.read(*number)?.into_iter().map(|step| {
                    let mut row = step.values;
                    row.insert(ACT.to_owned(), step.act.into());
                    row
                });
                let table = TableDefinition {
                    rows: rows.collect(),
                    ..TableDefinition::default()
                };
                Ok((name.clone(), table))
            })
            .collect()
    }

    const fn dialogues(&self) -> DialogueReader<'_> {
        DialogueReader {
            executable: self.executable,
            dialogues: self.tables.dialogues,
            bindings: self.bindings.dialogue.as_slice(),
        }
    }

    fn reader(&self) -> CodeReader<'_> {
        CodeReader {
            executable: self.executable,
            operand_kinds: &self.bindings.operand_kinds,
        }
    }

    fn steps(&self, pointer: Address) -> Result<Vec<StoryStep>, ImportError> {
        let list = self.executable.pointer(pointer)?;
        self.reader().steps(list, &self.bindings.steps)
    }

    fn conditions(&self, pointer: Address) -> Result<Vec<Vec<Condition>>, ImportError> {
        let list = self.executable.pointer(pointer)?;
        self.reader().conditions(list, &self.bindings.conditions)
    }
}
