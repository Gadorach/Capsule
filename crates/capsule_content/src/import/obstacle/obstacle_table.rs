use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use crate::definition::obstacle::DebrisPiece;

const RECORD_SIZE: u32 = 0x14;
const HEALTH: u32 = 0x00;
const COLLIDERS: u32 = 0x02;
const SIDES: u32 = 0x04;
const HEIGHT: u32 = 0x08;
const DEBRIS: u32 = 0x0c;
const WAIT: u32 = 0x10;

const DEBRIS_SIZE: u32 = 24;
const DEBRIS_PIECE: u32 = 0;
const DEBRIS_OFFSET: u32 = 4;

/// Sides of the shape of an obstacle whose surfaces keep their own.
const OWN_SIDES: i8 = 0;

/// What the disc knows about a kind of obstacle.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ObstacleRecord {
    pub(super) health: f32,
    /// Number of the group of its volumes.
    pub(super) colliders: usize,
    /// Whether its shape shows both sides of its surfaces.
    pub(super) shows_both_sides: bool,
    pub(super) height: f32,
    pub(super) debris: Vec<DebrisPiece>,
    /// Ticks before it comes back, or nothing when it never does.
    pub(super) wait_ticks: Option<u32>,
}

/// The table of the kinds of obstacles.
pub(super) struct ObstacleTable<'a> {
    pub(super) executable: &'a DolExecutable,
    pub(super) address: Address,
}

impl ObstacleTable<'_> {
    pub(super) fn record(&self, kind: u8) -> Result<ObstacleRecord, DolExecutableError> {
        let field = |field| self.address.offset(u32::from(kind) * RECORD_SIZE + field);
        let debris = self.executable.pointer(field(DEBRIS))?;
        Ok(ObstacleRecord {
            health: self.executable.i16(field(HEALTH))?.into(),
            colliders: self.executable.u16(field(COLLIDERS))?.into(),
            shows_both_sides: self.executable.i8(field(SIDES))? != OWN_SIDES,
            height: self.executable.f32(field(HEIGHT))?,
            debris: debris.map_or(Ok(Vec::new()), |debris| self.debris(debris))?,
            wait_ticks: u32::try_from(self.executable.i16(field(WAIT))?).ok(),
        })
    }

    /// The list of what it breaks into, which ends at the first piece that is not one.
    fn debris(&self, list: Address) -> Result<Vec<DebrisPiece>, DolExecutableError> {
        let mut pieces = Vec::new();
        for record in (0..).map(|index| list.offset(index * DEBRIS_SIZE)) {
            let piece = self.executable.u32(record.offset(DEBRIS_PIECE))?.cast_signed();
            let Ok(piece) = usize::try_from(piece) else {
                break;
            };
            pieces.push(DebrisPiece {
                piece,
                offset: self.executable.vector3(record.offset(DEBRIS_OFFSET))?,
            });
        }
        Ok(pieces)
    }
}
