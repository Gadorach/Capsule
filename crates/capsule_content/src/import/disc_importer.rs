use std::collections::BTreeMap;

use capsule_disc::executable::DolExecutable;
use serde::Serialize;

use super::audio::AudioImporter;
use super::borg_importer::{BorgImporter, affinity_id};
use super::campaign::{CampaignImporter, commander_id};
use super::effect::EffectReader;
use super::film_table::read_films;
use super::glow_table::read_glows;
use super::light_fade_table::read_light_fades;
use super::mind::MindImporter;
use super::name_table::{read_alphabet, read_label, read_phrase};
use super::obstacle::ObstacleImporter;
use super::record::TableReader;
use super::rumble_table::read_rumble;
use super::shot_table::ShotTable;
use super::stage_importer::{STAGE_COUNT, StageImporter};
use super::stray_level_reader::StrayLevelReader;
use super::trail::TrailReader;
use super::unit_sounds::read_held_sounds;
use super::{ImportBindings, ImportError, RegionProfile};
use crate::asset::AssetSource;
use crate::definition::common::{DefinitionId, LocalisedText};
use crate::definition::{AffinityDefinition, DefinitionKind, TableDefinition};
use crate::layer::{DefinitionKey, Layer};

const LAYER_NAME: &str = "disc";
const STRAY_LEVELS: &str = "disc";
const AFFINITY_COUNT: u32 = 20;
const NUMBER_SIZE: u32 = 4;
const NEUTRAL: f32 = 1.0;
/// Field of the rules.
const COMBO_RESISTANCE: &str = "combo_resistance";
const BURST: &str = "burst";
const COMMANDER_GAINS: &str = "commander_gains";
/// Field of the rules.
const DAMAGE: &str = "damage";
/// Field of the rules.
const LEVELS: &str = "levels";
const TRAILS: &str = "trails";
/// Field of the rows of a list of texts.
const TEXT: &str = "text";

/// Reads the definitions of the original game from the player's disc.
#[derive(Debug)]
pub struct DiscImporter<'a> {
    /// Files of the disc.
    pub assets: &'a AssetSource,
    /// Where the disc keeps its tables.
    pub profile: &'a RegionProfile,
    /// How its files and tables become definitions.
    pub bindings: &'a ImportBindings,
}

impl DiscImporter<'_> {
    /// Reads every definition.
    ///
    /// # Errors
    /// Fails when the disc is damaged or does not match the profile.
    pub fn import(&self) -> Result<Layer, ImportError> {
        let executable = DolExecutable::open_checked(
            &self.assets.disc().image,
            self.profile.executable_sha256.as_deref(),
        )?;
        let mut layer = Layer::new(LAYER_NAME.to_owned());

        let common_colliders = self.assets.read(&self.bindings.borgs.common_colliders)?;
        let borgs = BorgImporter {
            assets: self.assets,
            executable: &executable,
            profile: self.profile,
            bindings: &self.bindings.borgs,
            common_colliders: &common_colliders,
            camera_shots: &self.bindings.camera_shots.ids,
        };
        let borgs = borgs.read()?;
        let stray_levels = StrayLevelReader {
            executable: &executable,
            tables: &self.profile.tables,
            bindings: &self.bindings.borgs,
            family_count: self.profile.family_count,
        };
        let stray_levels = stray_levels.read(&borgs.kinds)?;
        add(
            &mut layer,
            DefinitionKind::StrayLevels,
            vec![(STRAY_LEVELS.parse()?, stray_levels)],
        )?;
        add(&mut layer, DefinitionKind::Borg, borgs.definitions)?;
        let obstacles = ObstacleImporter {
            assets: self.assets,
            executable: &executable,
            tables: &self.profile.tables,
            bindings: &self.bindings.stages.obstacles,
            colliders: &common_colliders,
        };
        let obstacles = obstacles.read(STAGE_COUNT)?;
        let stages = StageImporter {
            assets: self.assets,
            executable: &executable,
            tables: &self.profile.tables,
            bindings: &self.bindings.stages,
            obstacles: &obstacles.by_stage,
            colliders: &common_colliders,
        };
        add(&mut layer, DefinitionKind::Stage, stages.read()?)?;
        add(
            &mut layer,
            DefinitionKind::Obstacle,
            obstacles.definitions.into_iter().collect(),
        )?;
        add(
            &mut layer,
            DefinitionKind::Affinity,
            self.read_affinities(&executable)?,
        )?;
        let campaign = CampaignImporter {
            executable: &executable,
            tables: &self.profile.campaign,
            bindings: &self.bindings.campaign,
            borg_names: &borgs.names,
            variant_counts: self.profile.tables.variant_counts,
            family_count: self.profile.family_count,
        };
        add(&mut layer, DefinitionKind::Mission, campaign.missions()?)?;
        add(&mut layer, DefinitionKind::Event, campaign.events()?)?;
        add(&mut layer, DefinitionKind::Commander, campaign.commanders()?)?;
        add(&mut layer, DefinitionKind::Group, campaign.groups()?)?;
        add(&mut layer, DefinitionKind::Palette, campaign.palette()?)?;
        add(&mut layer, DefinitionKind::Table, campaign.free_tables()?)?;
        add(&mut layer, DefinitionKind::Table, campaign.recipes()?)?;
        add(&mut layer, DefinitionKind::Table, campaign.lessons()?)?;
        let rumble = &self.bindings.rumble;
        let patterns = read_rumble(&executable, self.profile.tables.rumble_patterns, rumble)?;
        add(
            &mut layer,
            DefinitionKind::Table,
            vec![(rumble.id.clone(), patterns)],
        )?;
        let shots = ShotTable {
            executable: &executable,
            shots: self.profile.tables.camera_shots,
            groups: self.profile.tables.camera_shot_groups,
            bindings: &self.bindings.camera_shots,
        };
        add(&mut layer, DefinitionKind::CameraShots, shots.read()?)?;
        let fades = self.profile.tables.light_fades;
        let fades = read_light_fades(&executable, fades, &self.bindings.light_fades)?;
        add(&mut layer, DefinitionKind::LightFade, fades)?;
        let glows = read_glows(&executable, self.profile.tables.glows, &self.bindings.glows.ids)?;
        add(&mut layer, DefinitionKind::Glow, glows)?;
        add(&mut layer, DefinitionKind::Table, campaign.borg_list()?)?;
        add(&mut layer, DefinitionKind::Table, self.read_texts(&executable)?)?;
        add(&mut layer, DefinitionKind::Table, self.read_phrases(&executable)?)?;
        add(
            &mut layer,
            DefinitionKind::Table,
            self.read_letter_grids(&executable)?,
        )?;
        let layouts = TableReader {
            executable: &executable,
            bindings: &self.bindings.layouts,
            addresses: &self.profile.layouts,
        };
        add(&mut layer, DefinitionKind::Table, layouts.read()?)?;
        let minds = MindImporter {
            executable: &executable,
            tables: &self.profile.minds,
            bindings: &self.bindings.minds,
        };
        add(&mut layer, DefinitionKind::Table, minds.read()?)?;
        let effects = EffectReader {
            executable: &executable,
            tables: &self.profile.effect_tables,
            bindings: &self.bindings.effects,
        };
        add(&mut layer, DefinitionKind::Effect, effects.read()?)?;
        let audio = AudioImporter {
            assets: self.assets,
            executable: &executable,
            tables: &self.profile.audio,
            bindings: &self.bindings.audio,
        };
        add(&mut layer, DefinitionKind::Music, audio.musics()?)?;
        add(&mut layer, DefinitionKind::Jingle, audio.jingles()?)?;
        add(&mut layer, DefinitionKind::Voice, audio.voices()?)?;
        add(&mut layer, DefinitionKind::Sound, audio.sounds()?)?;
        add(&mut layer, DefinitionKind::Table, audio.free_tables()?)?;
        let tables = &self.profile.audio;
        let films = &self.bindings.audio.films;
        let films = read_films(&executable, tables.films, &tables.archive, films)?;
        add(&mut layer, DefinitionKind::Film, films)?;
        let held = &self.bindings.audio.held_sounds;
        let held = read_held_sounds(&executable, &self.profile.unit_sounds, held)?;
        add(&mut layer, DefinitionKind::Table, held)?;
        let key = DefinitionKey {
            kind: DefinitionKind::Rules,
            id: self.bindings.rules.id.clone(),
        };
        let rules = self.read_rules(&executable, &key)?;
        layer.definitions.insert(key, rules);
        Ok(layer)
    }

    /// The part of the rules the disc has.
    fn read_rules(
        &self,
        executable: &DolExecutable,
        key: &DefinitionKey,
    ) -> Result<toml::Table, ImportError> {
        let table = self.profile.tables.combo_resistance;
        let resistance = (0..self.bindings.rules.combo_length)
            .map(|hits| {
                let share = executable.f32(table.offset(hits * NUMBER_SIZE))?;
                Ok(toml::Value::Float(share.into()))
            })
            .collect::<Result<_, ImportError>>()?;
        let mut rules = toml::Table::new();
        rules.insert(COMBO_RESISTANCE.to_owned(), toml::Value::Array(resistance));
        let table = self.profile.tables.commander_gains;
        let gains = (1..self.bindings.rules.gaining_commanders)
            .map(|commander| {
                let gain = executable.f32(table.offset(commander * NUMBER_SIZE))?;
                Ok((
                    commander_id(commander)?.to_string(),
                    toml::Value::Float(gain.into()),
                ))
            })
            .collect::<Result<_, ImportError>>()?;
        let burst = toml::Table::from_iter([(COMMANDER_GAINS.to_owned(), toml::Value::Table(gains))]);
        rules.insert(BURST.to_owned(), toml::Value::Table(burst));
        let damage = self.profile.damage.read(executable, &self.bindings.rules)?;
        let trails = TrailReader {
            executable,
            tables: &self.profile.trails,
            bindings: &self.bindings.borgs.trails,
        };
        let trails = trails.rules(&self.bindings.borgs.colours)?;
        let unwritable = |source| ImportError::Unwritable {
            key: key.clone(),
            source,
        };
        let damage = toml::Value::try_from(damage).map_err(unwritable)?;
        rules.insert(DAMAGE.to_owned(), damage);
        let trails = toml::Value::try_from(trails).map_err(unwritable)?;
        rules.insert(TRAILS.to_owned(), trails);
        let levels = self.profile.levels.read(executable, &self.bindings.rules)?;
        let levels = toml::Value::try_from(levels).map_err(unwritable)?;
        rules.insert(LEVELS.to_owned(), levels);
        Ok(rules)
    }

    /// The lists of texts, each one as a table whose rows have a text.
    fn read_texts(
        &self,
        executable: &DolExecutable,
    ) -> Result<Vec<(DefinitionId, TableDefinition)>, ImportError> {
        let lists = self.profile.texts.iter();
        lists
            .map(|(id, source)| {
                let rows = (0..source.count)
                    .map(|position| {
                        let read = if source.is_alphabet {
                            read_alphabet
                        } else {
                            read_label
                        };
                        Ok(text_row(read(executable, &source.languages, position)?))
                    })
                    .collect::<Result<_, ImportError>>()?;
                Ok((id.clone(), text_table(rows)))
            })
            .collect()
    }

    /// The texts that are in no list, as tables whose rows have a text.
    fn read_phrases(
        &self,
        executable: &DolExecutable,
    ) -> Result<Vec<(DefinitionId, TableDefinition)>, ImportError> {
        let phrases = self.profile.phrases.iter();
        phrases
            .map(|(id, languages)| {
                let count = languages.values().map(|source| source.places.len()).max();
                let rows = (0..count.unwrap_or_default())
                    .map(|row| Ok(text_row(read_phrase(executable, languages, row)?)))
                    .collect::<Result<_, ImportError>>()?;
                Ok((id.clone(), text_table(rows)))
            })
            .collect()
    }

    /// The grids of letters, as tables whose rows have the letters of a row of the grid.
    fn read_letter_grids(
        &self,
        executable: &DolExecutable,
    ) -> Result<Vec<(DefinitionId, TableDefinition)>, ImportError> {
        let grids = self.profile.letter_grids.iter();
        grids
            .map(|(id, source)| {
                let rows = source.read(executable)?.into_iter().map(text_row).collect();
                Ok((id.clone(), text_table(rows)))
            })
            .collect()
    }

    fn read_affinities(
        &self,
        executable: &DolExecutable,
    ) -> Result<Vec<(DefinitionId, AffinityDefinition)>, ImportError> {
        let chart = self.profile.tables.affinity_chart;
        (0..AFFINITY_COUNT)
            .map(|target| {
                let mut damage_from = BTreeMap::new();
                for attacker in 0..AFFINITY_COUNT {
                    let position = target * AFFINITY_COUNT + attacker;
                    let multiplier = executable.f32(chart.offset(position * NUMBER_SIZE))?;
                    if multiplier != NEUTRAL {
                        damage_from.insert(affinity_id(attacker)?, multiplier);
                    }
                }
                let affinity = AffinityDefinition {
                    name: LocalisedText::default(),
                    damage_from,
                };
                Ok((affinity_id(target)?, affinity))
            })
            .collect()
    }
}

/// A row whose only field is a text.
fn text_row(text: LocalisedText) -> toml::Table {
    let text = text.0.into_iter().map(|(language, text)| (language, text.into()));
    let text = toml::Value::Table(text.collect());
    toml::Table::from_iter([(TEXT.to_owned(), text)])
}

fn text_table(rows: Vec<toml::Table>) -> TableDefinition {
    TableDefinition {
        rows,
        values: toml::Table::new(),
    }
}

fn add<T: Serialize>(
    layer: &mut Layer,
    kind: DefinitionKind,
    definitions: Vec<(DefinitionId, T)>,
) -> Result<(), ImportError> {
    for (id, definition) in definitions {
        let key = DefinitionKey { kind, id };
        let table = toml::Table::try_from(&definition).map_err(|source| ImportError::Unwritable {
            key: key.clone(),
            source,
        })?;
        layer.definitions.insert(key, table);
    }
    Ok(())
}
