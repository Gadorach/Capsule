use capsule_disc::bytes::{ByteView, OutOfBounds};

use crate::definition::borg::combat::{Shape, SwingHit, SwingSpan, Volume};

/// Bytes of a record.
pub(super) const COLLIDER_SIZE: usize = 0x50;
/// A list of records ends at the first number with this value.
pub(super) const LIST_END: u8 = 0xff;

const SHAPE: usize = 0x00;
const JOINT: usize = 0x01;
pub(super) const FLAGS: usize = 0x02;
const STRIKE: usize = 0x04;
const STARTS_AT: usize = 0x06;
pub(super) const ENDS_AT: usize = 0x08;
const CENTRE: usize = 0x0c;
const CENTRE_HEIGHT: usize = 0x10;
const SPHERE_RADIUS: usize = 0x18;
const BOX_HALF_SIZE: usize = 0x18;
const CAPSULE_HALF_LENGTH: usize = 0x18;
const CAPSULE_HALF_HEIGHT: usize = 0x1c;
const CAPSULE_RADIUS: usize = 0x24;
const QUAD_RADIUS: usize = 0x18;
const QUAD_CORNERS: usize = 0x1c;
const CYLINDER_HALF_HEIGHT: usize = 0x18;
const CYLINDER_RADIUS: usize = 0x1c;
const VECTOR_SIZE: usize = 12;

const SPHERE: u8 = 0;
const BOX: u8 = 1;
const CAPSULE: u8 = 2;
const QUAD: u8 = 3;
const CYLINDER: u8 = 4;
/// A capsule without its round ends, which is always upright.
const FLAT_CAPSULE: u8 = 5;

pub(super) const STRIKES: u16 = 0x01;
pub(super) const CAN_BE_STRUCK: u16 = 0x02;
pub(super) const PUSHES_UNITS: u16 = 0x04;
/// The walls and what stands on the stages keep it out.
pub(super) const IS_KEPT_OUT: u16 = 0x08;
pub(super) const STANDS: u16 = 0x10;
pub(super) const CARRIES_UNITS: u16 = 0x20;
pub(super) const GUARDS: u16 = 0x40;
pub(super) const STRIKES_UNITS: u16 = 0x80;
/// The part of what is aimed at that the aim stays on.
pub(super) const IS_FOLLOWED: u16 = 0x200;
pub(super) const CAN_BE_AIMED_AT: u16 = 0x400;
/// It only strikes the volumes that have a mark no unit and no shot has.
pub(super) const STRIKES_MARKED: u16 = 0x4000;

/// The volume follows the unit instead of a joint.
const FREE_JOINT: u8 = 0x80;
/// Last frame of a volume that stays until the swing stops, the ones below leaving with the sequence.
const STAYS: i16 = -1;

/// A volume of the disc.
pub(super) struct ColliderRecord<'a> {
    file: ByteView<'a>,
    start: usize,
}

impl<'a> ColliderRecord<'a> {
    /// The record with a number, among those that start at a position of a file.
    pub(super) fn new(file: ByteView<'a>, records: usize, number: u8) -> Self {
        Self {
            file,
            start: records + usize::from(number) * COLLIDER_SIZE,
        }
    }

    /// What it does.
    pub(super) fn flags(&self) -> Result<u16, OutOfBounds> {
        self.file.u16(self.start + FLAGS)
    }

    /// Height of the centre and radius of a sphere, or nothing for another shape.
    pub(super) fn sphere(&self) -> Result<Option<(f32, f32)>, OutOfBounds> {
        Ok(if self.file.u8(self.start + SHAPE)? == SPHERE {
            let height = self.file.f32(self.start + CENTRE_HEIGHT)?;
            Some((height, self.file.f32(self.start + SPHERE_RADIUS)?))
        } else {
            None
        })
    }

    /// What it hits with or can be struck on, with the number of its strike.
    pub(super) fn hit(&self, strike_name: fn(u16) -> String) -> Result<Option<(u16, SwingHit)>, OutOfBounds> {
        let Some(volume) = self.volume()? else {
            return Ok(None);
        };
        let strike = self.file.u16(self.start + STRIKE)?;
        let hit = SwingHit {
            strike: strike_name(strike),
            volume,
            span: self.span()?,
            strikes_only_units: self.flags()? & (STRIKES | STRIKES_UNITS) == STRIKES_UNITS,
        };
        Ok(Some((strike, hit)))
    }

    /// How long it is there once its swing has started.
    pub(super) fn span(&self) -> Result<SwingSpan, OutOfBounds> {
        Ok(SwingSpan {
            starts_at: u32::try_from(self.file.i16(self.start + STARTS_AT)?).unwrap_or_default(),
            ends_at: u32::try_from(self.file.i16(self.start + ENDS_AT)?).ok(),
            leaves_with_sequence: self.file.i16(self.start + ENDS_AT)? < STAYS,
        })
    }

    /// Where it is, or nothing when its shape is of a kind that touches nobody.
    pub(super) fn volume(&self) -> Result<Option<Volume>, OutOfBounds> {
        let joint = self.file.u8(self.start + JOINT)?;
        let shape = match self.file.u8(self.start + SHAPE)? {
            SPHERE => Shape::Sphere {
                radius: self.file.f32(self.start + SPHERE_RADIUS)?,
            },
            BOX => Shape::Box {
                half_size: self.file.vector3(self.start + BOX_HALF_SIZE)?,
            },
            CYLINDER => Shape::Cylinder {
                half_height: self.file.f32(self.start + CYLINDER_HALF_HEIGHT)?,
                radius: self.file.f32(self.start + CYLINDER_RADIUS)?,
            },
            FLAT_CAPSULE => Shape::Cylinder {
                half_height: self.file.f32(self.start + CAPSULE_HALF_HEIGHT)?,
                radius: self.file.f32(self.start + CAPSULE_RADIUS)?,
            },
            CAPSULE => Shape::Capsule {
                half_length: self.file.vector3(self.start + CAPSULE_HALF_LENGTH)?,
                radius: self.file.f32(self.start + CAPSULE_RADIUS)?,
            },
            QUAD => {
                let mut corners = [[0.0; 3]; 4];
                for (index, corner) in corners.iter_mut().enumerate() {
                    *corner = self
                        .file
                        .vector3(self.start + QUAD_CORNERS + index * VECTOR_SIZE)?;
                }
                Shape::Quad {
                    corners,
                    radius: self.file.f32(self.start + QUAD_RADIUS)?,
                }
            }
            _ => return Ok(None),
        };
        Ok(Some(Volume {
            joint: (joint & FREE_JOINT == 0).then_some(joint.into()),
            centre: self.file.vector3(self.start + CENTRE)?,
            shape,
        }))
    }
}
