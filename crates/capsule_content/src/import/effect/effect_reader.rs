use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::{EffectBinding, EffectBindings, EffectRecords, RecordForm, SprayBinding};
use crate::definition::common::{DefinitionId, moments_from};
use crate::definition::effect::{EffectDefinition, EffectPiece, EffectSpray, ThrownPiece};
use crate::import::ImportError;

const NUMBER_SIZE: u32 = 4;
/// Place of the opacities after the sizes.
const OPACITIES: u32 = 0x04;
/// Place of the length of a piece, in two bytes, or in one when marks take the first one.
const TICKS: u32 = 0x02;
const PLACED_TICKS: u32 = 0x03;
/// Place of the number of a piece that has a mark before it, and what the mark is for the colours of its team.
const COLOURED_PIECE: u32 = 0x01;
const TEAM_COLOURS: u8 = 0x01;
/// Place of the number of the piece of the other side.
const OTHER_SIDE_PIECE: u32 = 0x01;
/// Limits of the numbers of a spray: two for each of them.
const RANGE_SIZE: u32 = 2 * NUMBER_SIZE;
const RANGES: u32 = 4;
/// A piece with a place of its own, and where this place is after its number.
const THROWN_SIZE: u32 = 0x10;
const THROWN_PLACE: u32 = 0x04;

/// Reads the effects of the disc.
pub(in crate::import) struct EffectReader<'a> {
    pub(in crate::import) executable: &'a DolExecutable,
    /// Where each table is.
    pub(in crate::import) tables: &'a BTreeMap<String, Address>,
    pub(in crate::import) bindings: &'a EffectBindings,
}

impl EffectReader<'_> {
    /// Every effect.
    pub(in crate::import) fn read(&self) -> Result<Vec<(DefinitionId, EffectDefinition)>, ImportError> {
        let effects = self.bindings.from.iter();
        effects
            .map(|(id, binding)| Ok((id.clone(), self.effect(id, binding)?)))
            .collect()
    }

    fn effect(&self, id: &DefinitionId, binding: &EffectBinding) -> Result<EffectDefinition, ImportError> {
        let mut pieces = Vec::new();
        for records in &binding.pieces {
            pieces.extend(self.pieces(self.table(id, &records.table)?, records)?);
        }
        let sprays = binding.sprays.iter().map(|spray| self.spray(id, spray));
        Ok(EffectDefinition {
            scene: (!binding.is_own).then(|| self.bindings.scene.clone()),
            pieces,
            sprays: sprays.collect::<Result<_, _>>()?,
            ..EffectDefinition::default()
        })
    }

    fn table(&self, id: &DefinitionId, name: &str) -> Result<Address, ImportError> {
        let table = self.tables.get(name).copied();
        table.ok_or_else(|| ImportError::MissingEffectTable {
            effect: id.clone(),
            table: name.to_owned(),
        })
    }

    fn pieces(
        &self,
        table: Address,
        records: &EffectRecords,
    ) -> Result<Vec<EffectPiece>, DolExecutableError> {
        let mut pieces: Vec<EffectPiece> = Vec::new();
        let mut read = (0..records.count)
            .map(|position| self.piece(table, records.first + position, records))
            .collect::<Result<Vec<_>, _>>()?;
        if records.in_turn {
            follow(&mut read);
        }
        for delay in &records.delays {
            pieces.extend(read.iter().map(|piece| EffectPiece {
                delay: piece.delay + delay,
                ..piece.clone()
            }));
        }
        Ok(pieces)
    }

    fn piece(
        &self,
        table: Address,
        position: u32,
        records: &EffectRecords,
    ) -> Result<EffectPiece, DolExecutableError> {
        let executable = self.executable;
        let form = records.form;
        let record = if form.is_shared() {
            table
        } else {
            table.offset(position * form.size())
        };
        let piece = match form {
            RecordForm::Plain => usize::from(executable.u16(record)?),
            RecordForm::Marked | RecordForm::Placed | RecordForm::Sided | RecordForm::Varied => {
                usize::from(executable.u8(record)?)
            }
            RecordForm::Several => usize::from(executable.u8(record.offset(position))?),
            RecordForm::Coloured => usize::from(executable.u8(record.offset(COLOURED_PIECE))?),
        };
        let has_team_colours = form == RecordForm::Coloured && executable.u8(record)? & TEAM_COLOURS != 0;
        let ticks = match form {
            RecordForm::Plain | RecordForm::Marked | RecordForm::Coloured | RecordForm::Varied => {
                u32::from(executable.u16(record.offset(TICKS))?)
            }
            RecordForm::Placed | RecordForm::Sided | RecordForm::Several => {
                u32::from(executable.u8(record.offset(PLACED_TICKS))?)
            }
        };
        let other_teams = match form {
            RecordForm::Sided => vec![usize::from(executable.u8(record.offset(OTHER_SIDE_PIECE))?)],
            _ => Vec::new(),
        };
        let tracks = record.offset(form.tracks());
        let opacities = if form == RecordForm::Several || !records.opacities.is_empty() {
            records.opacities.clone()
        } else {
            self.track(tracks.offset(OPACITIES))?
        };
        let sizes = if form == RecordForm::Varied {
            let ways = executable.pointer(tracks)?;
            let way = ways.map(|ways| self.track(ways.offset(position * NUMBER_SIZE)));
            way.transpose()?.unwrap_or_default()
        } else {
            self.track(tracks)?
        };
        let ticks = records.ticks.unwrap_or(ticks);
        let start = records.started as f32;
        Ok(EffectPiece {
            piece,
            other_teams,
            delay: 0,
            ticks: Some(ticks.saturating_sub(records.started)),
            sizes: moments_from(&sizes, start),
            pulse: records.pulse.clone(),
            opacities: moments_from(&opacities, start),
            rise: records.rise,
            any_turn: records.any_turn,
            spin: records.spin,
            shared_spin: records.shared_spin,
            facing: records.facing,
            frame: records.frame.filter(|_| !has_team_colours),
            ..EffectPiece::default()
        })
    }

    /// The moments of a track, each one starting with its tick.
    fn track<const SIZE: usize>(&self, pointer: Address) -> Result<Vec<[f32; SIZE]>, DolExecutableError> {
        let mut moments = Vec::new();
        let Some(mut place) = self.executable.pointer(pointer)? else {
            return Ok(moments);
        };
        loop {
            // A moment before the first one ends the track.
            let Ok(tick) = u16::try_from(self.executable.u32(place)?) else {
                return Ok(moments);
            };
            let mut moment = [f32::from(tick); SIZE];
            for value in moment.iter_mut().skip(1) {
                place = place.offset(NUMBER_SIZE);
                *value = self.executable.f32(place)?;
            }
            moments.push(moment);
            place = place.offset(NUMBER_SIZE);
        }
    }

    fn spray(&self, id: &DefinitionId, binding: &SprayBinding) -> Result<EffectSpray, ImportError> {
        let mut spray = binding.spray.clone();
        if let Some(thrown) = &binding.thrown {
            let table = self.table(id, &thrown.table)?;
            let pieces = (0..thrown.count).map(|position| self.thrown_piece(table, position));
            spray.thrown = pieces.collect::<Result<_, _>>()?;
        }
        if let Some(speeds) = &binding.speeds {
            let table = self.table(id, &speeds.table)?;
            let speed = |position| {
                let speed = self.executable.f32(table.offset(position * NUMBER_SIZE))?;
                Ok::<_, DolExecutableError>(speed * speeds.scale)
            };
            spray.speed_choices = (0..speeds.count).map(speed).collect::<Result<_, _>>()?;
        }
        let Some(ranges) = &binding.ranges else {
            return Ok(spray);
        };
        let record = self.table(id, &ranges.table)?;
        let record = record.offset(ranges.record * RANGES * RANGE_SIZE);
        let range = |position: u32| {
            let place = record.offset(position * RANGE_SIZE);
            let limit = |place| self.executable.f32(place);
            Ok::<_, DolExecutableError>([limit(place)?, limit(place.offset(NUMBER_SIZE))?])
        };
        spray.sizes = range(0)?;
        spray.speeds = range(1)?;
        spray.distances = range(2)?;
        if let Some(trail) = &mut spray.trail {
            trail.lengths = range(3)?;
        }
        Ok(spray)
    }

    fn thrown_piece(&self, table: Address, position: u32) -> Result<ThrownPiece, DolExecutableError> {
        let record = table.offset(position * THROWN_SIZE);
        let place = |axis: u32| {
            self.executable
                .f32(record.offset(THROWN_PLACE + axis * NUMBER_SIZE))
        };
        Ok(ThrownPiece {
            piece: self.executable.u32(record)? as usize,
            place: [place(0)?, place(1)?, place(2)?],
        })
    }
}

/// Makes each piece start where the previous one ends, with its size.
fn follow(pieces: &mut [EffectPiece]) {
    let mut start = 0;
    let mut scale = [1.0; 3];
    for piece in pieces {
        piece.delay = start;
        start = piece.end().unwrap_or(start);
        for [_, sizes @ ..] in &mut piece.sizes {
            for (size, scale) in sizes.iter_mut().zip(scale) {
                *size *= scale;
            }
        }
        if let Some([_, sizes @ ..]) = piece.sizes.last() {
            scale = *sizes;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset::{AssetName, AssetReference};

    /// A piece whose size changes in one of two ways, then the list of these ways, their tracks, and its opacities.
    fn varied_piece() -> DolExecutable {
        let words = [
            (4 << 24) + 20,
            0,
            0,
            0,
            TABLE.0 + 0x18,
            TABLE.0 + 0x48,
            TABLE.0 + 0x20,
            TABLE.0 + 0x34,
            0,
            1.0_f32.to_bits(),
            1.0_f32.to_bits(),
            1.0_f32.to_bits(),
            u32::MAX,
            0,
            2.0_f32.to_bits(),
            1.0_f32.to_bits(),
            1.0_f32.to_bits(),
            u32::MAX,
            0,
            0.5_f32.to_bits(),
            u32::MAX,
        ];
        let bytes = words.into_iter().flat_map(u32::to_be_bytes).collect();
        DolExecutable::new([(TABLE, bytes)])
    }

    /// Three pieces that last 15 ticks, and the track of their size.
    fn several_pieces() -> DolExecutable {
        let words = [
            0x0708_090f,
            TABLE.0 + 0x08,
            0,
            0.5_f32.to_bits(),
            1.0_f32.to_bits(),
            1.0_f32.to_bits(),
            u32::MAX,
        ];
        let bytes = words.into_iter().flat_map(u32::to_be_bytes).collect();
        DolExecutable::new([(TABLE, bytes)])
    }

    /// A table with two records, then their tracks.
    fn executable() -> DolExecutable {
        let words = [
            // The piece 31 for 10 ticks, whose opacity never changes.
            (31 << 16) + 10,
            TABLE.0 + 0x18,
            0,
            // The piece 32 for 15 ticks.
            (32 << 16) + 15,
            TABLE.0 + 0x18,
            TABLE.0 + 0x3c,
            // Sizes.
            0,
            1.0_f32.to_bits(),
            1.0_f32.to_bits(),
            1.0_f32.to_bits(),
            10,
            1.5_f32.to_bits(),
            2.0_f32.to_bits(),
            1.0_f32.to_bits(),
            u32::MAX,
            // Opacities.
            0,
            1.0_f32.to_bits(),
            15,
            0.0_f32.to_bits(),
            u32::MAX,
        ];
        let bytes = words.into_iter().flat_map(u32::to_be_bytes).collect();
        DolExecutable::new([(TABLE, bytes)])
    }

    const TABLE: Address = Address(0x8000_4000);

    fn read(records: EffectRecords) -> EffectDefinition {
        read_from(&executable(), records)
    }

    fn read_from(executable: &DolExecutable, records: EffectRecords) -> EffectDefinition {
        let id = "dust".parse::<DefinitionId>().unwrap();
        let bindings = EffectBindings {
            scene: AssetReference::whole(AssetName::try_from("scene.arc".to_owned()).unwrap()),
            from: BTreeMap::from([(
                id,
                EffectBinding {
                    pieces: vec![records],
                    ..EffectBinding::default()
                },
            )]),
        };
        let reader = EffectReader {
            executable,
            tables: &BTreeMap::from([("dust".to_owned(), TABLE)]),
            bindings: &bindings,
        };
        let mut effects = reader.read().unwrap();
        effects.pop().unwrap().1
    }

    fn records() -> EffectRecords {
        EffectRecords {
            table: "dust".to_owned(),
            first: 0,
            count: 2,
            form: RecordForm::Plain,
            in_turn: false,
            delays: vec![0],
            started: 0,
            ticks: None,
            opacities: Vec::new(),
            pulse: Vec::new(),
            rise: 0.0,
            any_turn: [false; 3],
            spin: [0.0; 3],
            shared_spin: None,
            facing: None,
            frame: Some(0.0),
        }
    }

    #[test]
    fn a_record_gives_a_piece_with_its_tracks() {
        let pieces = read(records()).pieces;
        let first = &pieces[0];
        assert_eq!((first.piece, first.delay, first.ticks), (31, 0, Some(10)));
        assert_eq!(first.sizes, [[0.0, 1.0, 1.0, 1.0], [10.0, 1.5, 2.0, 1.0]]);
        assert!(first.opacities.is_empty());
        assert_eq!((pieces[1].piece, pieces[1].delay), (32, 0));
        assert_eq!(pieces[1].opacities, [[0.0, 1.0], [15.0, 0.0]]);
    }

    #[test]
    fn a_record_can_give_several_ways_to_change_the_size_of_its_piece() {
        let varied = EffectRecords {
            form: RecordForm::Varied,
            ..records()
        };
        let pieces = read_from(&varied_piece(), varied).pieces;
        assert!(
            pieces
                .iter()
                .all(|piece| (piece.piece, piece.ticks) == (4, Some(20)))
        );
        assert!(pieces.iter().all(|piece| piece.opacities == [[0.0, 0.5]]));
        assert_eq!(pieces[0].sizes, [[0.0, 1.0, 1.0, 1.0]]);
        assert_eq!(pieces[1].sizes, [[0.0, 2.0, 1.0, 1.0]]);
    }

    #[test]
    fn a_record_can_give_several_pieces_that_change_together() {
        let several = EffectRecords {
            form: RecordForm::Several,
            count: 3,
            ..records()
        };
        let pieces = read_from(&several_pieces(), several).pieces;
        let numbers = pieces.iter().map(|piece| piece.piece);
        assert_eq!(numbers.collect::<Vec<_>>(), [7, 8, 9]);
        assert!(
            pieces
                .iter()
                .all(|piece| piece.ticks == Some(15) && piece.opacities.is_empty())
        );
        assert!(pieces.iter().all(|piece| piece.sizes == [[0.0, 0.5, 1.0, 1.0]]));
    }

    #[test]
    fn a_piece_that_follows_another_one_starts_from_its_size() {
        let pieces = read(EffectRecords {
            in_turn: true,
            ..records()
        })
        .pieces;
        assert_eq!((pieces[1].delay, pieces[1].end()), (10, Some(25)));
        assert_eq!(pieces[1].sizes, [[0.0, 1.5, 2.0, 1.0], [10.0, 2.25, 4.0, 1.0]]);
    }

    #[test]
    fn a_piece_can_appear_when_its_life_has_already_started() {
        let pieces = read(EffectRecords {
            started: 5,
            ..records()
        })
        .pieces;
        assert_eq!((pieces[0].delay, pieces[0].ticks), (0, Some(5)));
        assert_eq!(pieces[0].sizes, [[0.0, 1.25, 1.5, 1.0], [5.0, 1.5, 2.0, 1.0]]);
        assert!(pieces[0].opacities.is_empty());
    }

    #[test]
    fn each_copy_of_a_piece_has_its_own_delay() {
        let pieces = read(EffectRecords {
            first: 1,
            count: 1,
            delays: vec![0, 0, 2],
            ..records()
        })
        .pieces;
        assert!(pieces.iter().all(|piece| piece.piece == 32));
        assert_eq!(
            pieces.iter().map(|piece| piece.delay).collect::<Vec<_>>(),
            [0, 0, 2]
        );
    }
}
