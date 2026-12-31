use capsule_disc::bytes::ByteView;
use capsule_disc::executable::DolExecutable;

use super::bank_entry::BankEntry;
use super::bank_programs::BankPiece;
use super::sound_bank::SoundBank;
use super::voice_reader::{VoiceReader, recording_name};
use super::{AudioBindings, AudioTables};
use crate::asset::{AssetName, AssetReference, AssetSource};
use crate::definition::audio::{
    RecordingDefinition, SoundDefinition, SoundLayer, VoiceDefinition, VoiceOccasion,
};
use crate::definition::common::{DefinitionId, InvalidDefinitionId};
use crate::definition::{DefinitionKind, TableDefinition};
use crate::import::ImportError;
use crate::layer::DefinitionKey;

const NUMBER_SIZE: u32 = 4;

/// Ends of the names of the files of a bank: the list of the sounds, their description and the recordings.
const BANK_LIST: &str = "tsb";
const BANK_DESCRIPTION: &str = "chd";
const BANK_RECORDINGS: &str = "dpk";
/// Numbers of sounds each bank takes.
const BANK_SIZE: usize = 0x80;

/// Volume of a short sound that is as loud as it can be: the levels of the driver and of the bank, out of 16.
const EFFECT_VOLUME: f32 = (15.0 / 16.0) * (15.0 / 16.0);

/// Records of the table of the release rates between two rates a sample can name.
const RELEASE_STEP: u32 = 2;
/// The level a sound fades from, in the unit of the release rates.
const RELEASE_LEVEL: f64 = 0x7ff_ffff as f64;
/// Length of a step of the envelope, in seconds.
const ENVELOPE_STEP: f64 = 0.005;

/// Table that receives the music of the last battle of a course.
const FINAL_MUSIC: &str = "final_music";
/// Field of the number of the music.
const MUSIC: &str = "music";

/// Table that receives how often the units speak.
const OCCASIONS: &str = "voice_occasions";
const OCCASION_SIZE: u32 = 4;
const OCCASION_CHANCE: u32 = 0;
const OCCASION_OWN_VOICE: u32 = 1;
const OCCASION_PRIORITY: u32 = 2;
const OCCASION_FACE: u32 = 3;

/// Reads what is heard.
#[derive(Debug)]
pub(in crate::import) struct AudioImporter<'a> {
    /// Files of the disc.
    pub(in crate::import) assets: &'a AssetSource,
    /// The executable of the disc.
    pub(in crate::import) executable: &'a DolExecutable,
    /// Where its tables are.
    pub(in crate::import) tables: &'a AudioTables,
    /// How they become definitions.
    pub(in crate::import) bindings: &'a AudioBindings,
}

impl AudioImporter<'_> {
    /// The music.
    pub(in crate::import) fn musics(&self) -> Result<Vec<(DefinitionId, RecordingDefinition)>, ImportError> {
        (0..self.bindings.music_count)
            .map(|number| {
                let position = self.tables.musics.offset(number * NUMBER_SIZE);
                let file = self.executable.u32(position)?;
                let id = format!("music_{number:02}").parse()?;
                Ok((id, self.recording(number, file)?))
            })
            .collect()
    }

    /// The jingles.
    pub(in crate::import) fn jingles(&self) -> Result<Vec<(DefinitionId, RecordingDefinition)>, ImportError> {
        let numbers = self.bindings.jingles.iter();
        numbers
            .map(|number| {
                let id = format!("jingle_{number}").parse()?;
                Ok((id, self.recording(*number, *number)?))
            })
            .collect()
    }

    /// The voices.
    pub(in crate::import) fn voices(&self) -> Result<Vec<(DefinitionId, VoiceDefinition)>, ImportError> {
        let reader = VoiceReader {
            executable: self.executable,
            tables: self.tables,
            speaker_count: self.bindings.speaker_count,
            occasions: &self.bindings.voice_occasions,
        };
        let voices = reader.read()?.into_iter().enumerate();
        voices
            .map(|(number, voice)| Ok((format!("voice_{number:02}").parse()?, voice)))
            .collect()
    }

    /// The values that are not sounds.
    pub(in crate::import) fn free_tables(&self) -> Result<Vec<(DefinitionId, TableDefinition)>, ImportError> {
        let occasions = OCCASIONS.parse()?;
        let rows = self.occasions(&occasions)?;
        let final_music = music_table([self.tables.final_music]);
        let mut tables = vec![(FINAL_MUSIC.parse()?, final_music), (occasions, rows)];
        for (name, list) in &self.tables.drawn_musics {
            let count = self.bindings.drawn_musics.get(name).copied().unwrap_or_default();
            let musics = (0..count).map(|index| self.executable.u32(list.offset(index * NUMBER_SIZE)));
            let musics = musics.collect::<Result<Vec<_>, _>>()?;
            tables.push((name.clone(), music_table(musics)));
        }
        Ok(tables)
    }

    /// How often the units speak on each occasion.
    fn occasions(&self, id: &DefinitionId) -> Result<TableDefinition, ImportError> {
        let rows = (0..)
            .zip(&self.bindings.voice_occasions)
            .map(|(index, occasion)| {
                let record = self.tables.voice_occasions.offset(index * OCCASION_SIZE);
                let field = |position| self.executable.u8(record.offset(position));
                let occasion = VoiceOccasion {
                    occasion: occasion.clone(),
                    chance: field(OCCASION_CHANCE)?.into(),
                    own_voice_chance: field(OCCASION_OWN_VOICE)?.into(),
                    priority: field(OCCASION_PRIORITY)?.into(),
                    shows_face: field(OCCASION_FACE)? != 0,
                };
                toml::Table::try_from(occasion).map_err(|source| ImportError::Unwritable {
                    key: DefinitionKey {
                        kind: DefinitionKind::Table,
                        id: id.clone(),
                    },
                    source,
                })
            });
        Ok(TableDefinition {
            rows: rows.collect::<Result<_, ImportError>>()?,
            values: toml::Table::new(),
        })
    }

    /// The short sounds.
    pub(in crate::import) fn sounds(&self) -> Result<Vec<(DefinitionId, SoundDefinition)>, ImportError> {
        let mut sounds = Vec::new();
        for (position, name) in self.bindings.banks.iter().enumerate() {
            let bank = self.read_bank(name)?;
            let first = position * BANK_SIZE;
            for sound in 0..bank.len() {
                let definition = self.sound(&bank, name, first, sound)?;
                if !definition.layers.is_empty() || !definition.ends.is_empty() {
                    sounds.push((self.sound_id(first + sound)?, definition));
                }
            }
        }
        Ok(sounds)
    }

    fn recording(&self, number: u32, file: u32) -> Result<RecordingDefinition, ImportError> {
        Ok(RecordingDefinition {
            number: Some(number.into()),
            file: recording_name(&self.tables.archive, file)?,
            volume: 1.0,
            repeats: None,
        })
    }

    fn read_bank(&self, name: &str) -> Result<SoundBank, ImportError> {
        let read = |extension| {
            let file = bank_file(name, extension)?;
            Ok::<_, ImportError>(self.assets.read(&AssetReference::whole(file))?)
        };
        let list = read(BANK_LIST)?;
        let description = read(BANK_DESCRIPTION)?;
        SoundBank::read(ByteView::new(&list), ByteView::new(&description)).map_err(|source| {
            ImportError::DamagedBank {
                bank: name.to_owned(),
                source,
            }
        })
    }

    fn sound(
        &self,
        bank: &SoundBank,
        name: &str,
        first: usize,
        sound: usize,
    ) -> Result<SoundDefinition, ImportError> {
        let mut layers = Vec::new();
        for (entry, pieces) in bank.layers(sound) {
            for piece in pieces {
                layers.push(self.layer(name, first, entry, *piece)?);
            }
        }
        let ends = bank.ended(sound).map_or_else(Vec::new, |key| {
            let sounds = 0..bank.len();
            let same = |sound: &usize| bank.layers(*sound).iter().any(|(entry, _)| entry.key == key);
            sounds.filter(same).collect()
        });
        Ok(SoundDefinition {
            number: i64::try_from(first + sound).ok(),
            layers,
            ends: ends
                .into_iter()
                .map(|sound| self.sound_id(first + sound))
                .collect::<Result<_, _>>()?,
        })
    }

    fn layer(
        &self,
        name: &str,
        first: usize,
        entry: BankEntry,
        piece: BankPiece,
    ) -> Result<SoundLayer, ImportError> {
        let rate = self
            .tables
            .release_rates
            .offset(piece.release * RELEASE_STEP * NUMBER_SIZE);
        let rate = self.executable.u32(rate)?;
        Ok(SoundLayer {
            file: bank_file(name, BANK_RECORDINGS)?,
            bank: Some(AssetReference::inside(
                bank_file(name, BANK_DESCRIPTION)?,
                piece.recording,
            )),
            volume: entry.volume * EFFECT_VOLUME,
            pan: piece.pan,
            release: RELEASE_LEVEL / f64::from(rate).max(1.0) * ENVELOPE_STEP,
            channel: Some(first + usize::from(entry.key.channel)),
            is_exclusive: entry.is_exclusive,
            priority: entry.priority,
        })
    }

    /// The name of a sound whose use is known, or one made from its number.
    fn sound_id(&self, number: usize) -> Result<DefinitionId, InvalidDefinitionId> {
        let mut names = self.bindings.sound_names.iter();
        let known = names.find(|(_, known)| usize::try_from(**known) == Ok(number));
        known.map_or_else(
            || format!("sound_{number:03}").parse(),
            |(name, _)| Ok(name.clone()),
        )
    }
}

fn bank_file(name: &str, extension: &str) -> Result<AssetName, ImportError> {
    Ok(format!("{name}.{extension}").try_into()?)
}

/// A table whose records each have the number of a piece of music.
fn music_table(musics: impl IntoIterator<Item = u32>) -> TableDefinition {
    let row = |music: u32| toml::Table::from_iter([(MUSIC.to_owned(), i64::from(music).into())]);
    TableDefinition {
        rows: musics.into_iter().map(row).collect(),
        values: toml::Table::new(),
    }
}
