use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::AudioTables;
use crate::asset::{AssetName, InvalidAssetName};
use crate::definition::audio::{MouthStep, VoiceClip, VoiceDefinition};
use crate::import::ImportError;

const POINTER_SIZE: u32 = 4;

const CLIP_SIZE: u32 = 4;
const CLIP_MOUTH: u32 = 2;
const CLIP_VOLUME: u32 = 3;
/// Loudest volume of a clip, which 0 also stands for.
const LOUDEST: u8 = 127;
/// Mouth of the clips during which nobody moves theirs.
const STILL_MOUTH: u32 = 0;

const MOUTH_STEP_SIZE: u32 = 8;
const MOUTH_STEP_PICTURE: u32 = 4;
/// Disc timestamps are microseconds. The terminator is 99 seconds.
const LAST_MOMENT: u32 = 99_000_000;
const MICROSECONDS: f64 = 1_000_000.0;

const LINE_SIZE: u32 = 8;
const LINE_CLIPS: u32 = 4;

/// Reads the voices.
#[derive(Debug, Clone, Copy)]
pub(super) struct VoiceReader<'a> {
    pub(super) executable: &'a DolExecutable,
    pub(super) tables: &'a AudioTables,
    /// Number of speakers.
    pub(super) speaker_count: u32,
    /// Occasions to speak in battle.
    pub(super) occasions: &'a [String],
}

impl VoiceReader<'_> {
    /// The voices, by number.
    pub(super) fn read(&self) -> Result<Vec<VoiceDefinition>, ImportError> {
        let clips = self.lists(self.tables.voices)?;
        let lines = self.lists(self.tables.voice_lines)?;
        (0..self.speaker_count)
            .map(|speaker| {
                let clips = self.clips(&clips, speaker)?;
                Ok(VoiceDefinition {
                    number: Some(speaker.into()),
                    lines: self.manners(&lines, speaker, &clips)?,
                    clips,
                })
            })
            .collect()
    }

    /// The list of each speaker, whose table comes after them.
    fn lists(&self, table: Address) -> Result<Lists, DolExecutableError> {
        let pointers = (0..self.speaker_count).map(|speaker| self.executable.table_pointer(table, speaker));
        Ok(Lists {
            table,
            pointers: pointers.collect::<Result<_, _>>()?,
        })
    }

    fn clips(&self, lists: &Lists, speaker: u32) -> Result<BTreeMap<String, VoiceClip>, ImportError> {
        let mouths = self.executable.table_pointer(self.tables.mouths, speaker)?;
        let Some((start, Some(end))) = lists.list(speaker) else {
            return Ok(BTreeMap::new());
        };
        (0..(end.0 - start.0) / CLIP_SIZE)
            .map(|index| {
                let record = start.offset(index * CLIP_SIZE);
                let mouth = self.executable.i8(record.offset(CLIP_MOUTH))?;
                let clip = VoiceClip {
                    file: recording_name(&self.tables.archive, self.executable.u16(record)?.into())?,
                    volume: clip_volume(self.executable.u8(record.offset(CLIP_VOLUME))?),
                    length: None,
                    mouth: match (mouths, u32::try_from(mouth)) {
                        (Some(mouths), Ok(mouth)) if mouth != STILL_MOUTH => self.mouth(mouths, mouth)?,
                        _ => Vec::new(),
                    },
                };
                Ok((index.to_string(), clip))
            })
            .collect()
    }

    fn mouth(&self, mouths: Address, number: u32) -> Result<Vec<MouthStep>, DolExecutableError> {
        let mut steps = Vec::new();
        let Some(mut record) = self.executable.table_pointer(mouths, number)? else {
            return Ok(steps);
        };
        loop {
            let moment = self.executable.u32(record)?;
            if moment >= LAST_MOMENT {
                return Ok(steps);
            }
            steps.push(MouthStep {
                time: f64::from(moment) / MICROSECONDS,
                picture: self.executable.u32(record.offset(MOUTH_STEP_PICTURE))?,
            });
            record = record.offset(MOUTH_STEP_SIZE);
        }
    }

    /// What someone says in battle, for each manner of speaking.
    ///
    /// A speaker who never fights has the lines of another one, without the clips.
    /// The other clips that do not exist keep their places in the lines, where nothing is said.
    fn manners(
        &self,
        lists: &Lists,
        speaker: u32,
        clips: &BTreeMap<String, VoiceClip>,
    ) -> Result<Vec<BTreeMap<String, Vec<String>>>, DolExecutableError> {
        let Some((mut pointer, end)) = lists.list(speaker) else {
            return Ok(Vec::new());
        };
        let mut manners = Vec::new();
        while end.is_none_or(|end| pointer < end) {
            let Some(lines) = self.executable.pointer(pointer)? else {
                break;
            };
            let mut lines = self.lines(lines)?;
            for clip in lines.values_mut().flatten() {
                if !clips.contains_key(clip) {
                    clip.clear();
                }
            }
            lines.retain(|_, choice| choice.iter().any(|clip| !clip.is_empty()));
            manners.push(lines);
            pointer = pointer.offset(POINTER_SIZE);
        }
        Ok(manners)
    }

    fn lines(&self, table: Address) -> Result<BTreeMap<String, Vec<String>>, DolExecutableError> {
        let mut lines = BTreeMap::new();
        for (index, occasion) in (0..).zip(self.occasions) {
            let line = table.offset(index * LINE_SIZE);
            let count = self.executable.u32(line)?;
            let Some(clips) = self.executable.pointer(line.offset(LINE_CLIPS))? else {
                continue;
            };
            let clips = self.executable.slice(clips, count as usize)?;
            let clips = clips.data().iter().map(ToString::to_string);
            lines.insert(occasion.clone(), clips.collect());
        }
        Ok(lines)
    }
}

/// Lists that follow each other, the table of their addresses coming after the last one when it is not elsewhere.
struct Lists {
    table: Address,
    pointers: Vec<Option<Address>>,
}

impl Lists {
    /// Where the list of a speaker starts, and where it ends if something is known to follow it.
    fn list(&self, speaker: u32) -> Option<(Address, Option<Address>)> {
        let start = (*self.pointers.get(speaker as usize)?)?;
        let others = self.pointers.iter().flatten().copied();
        let end = others
            .chain([self.table])
            .filter(|address| *address > start)
            .min();
        Some((start, end))
    }
}

/// How loud a clip is, from 0 to 1.
fn clip_volume(volume: u8) -> f32 {
    match volume {
        0 => 1.0,
        volume => f32::from(volume.min(LOUDEST)) / f32::from(LOUDEST),
    }
}

/// Name of a recording, by its position in the archive.
pub(in crate::import) fn recording_name(archive: &str, number: u32) -> Result<AssetName, InvalidAssetName> {
    format!("{archive}/{number}").try_into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_ends_where_the_next_one_starts() {
        let mut lists = Lists {
            table: Address(0x130),
            pointers: vec![
                Some(Address(0x100)),
                Some(Address(0x120)),
                Some(Address(0x100)),
                None,
            ],
        };
        assert_eq!(lists.list(0), Some((Address(0x100), Some(Address(0x120)))));
        assert_eq!(lists.list(1), Some((Address(0x120), Some(Address(0x130)))));
        assert_eq!(lists.list(2), lists.list(0));
        assert_eq!(lists.list(3), None);
        assert_eq!(lists.list(4), None);
        lists.table = Address(0x80);
        assert_eq!(lists.list(1), Some((Address(0x120), None)));
    }
}
