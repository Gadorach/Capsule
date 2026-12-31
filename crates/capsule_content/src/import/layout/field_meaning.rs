use serde::Deserialize;

use crate::import::binding::ProjectileTable;

/// What the number of a field stands for in the definition of a projectile, or of a part of a borg.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldMeaning {
    /// The number itself.
    #[default]
    Number,
    /// The number itself, or nothing when it is negative.
    Optional,
    /// Something that is true unless the number is 0.
    Truth,
    /// The same number along the three axes.
    Uniform,
    /// The text at this position of a list, or its last one beyond the end.
    Among(Vec<String>),
    /// An angle, or a list of angles, in 65536ths of a turn.
    Angle,
    /// The angle around one of three axes, by its position, in 65536ths of a turn.
    /// The angles around the other axes stay as other fields say, or are null.
    AngleAround(usize),
    /// An angle by its cosine.
    Cosine,
    /// An axis of a joint, by its number.
    Axis,
    /// An axis of a joint, by its number with a mark when it is reversed.
    SignedAxis,
    /// The axis with this number, turned by two angles in 65536ths of a turn.
    /// The second one turns it around the vertical axis, then the first one around the axis across.
    TurnedAxis(u8),
    /// The Z axis once turned by three angles in 65536ths of a turn: around X, then around Y, then around Z.
    Direction,
    /// Whether the axis of the record is reversed.
    Reversal,
    /// How the axes of a projectile lie along its way and its height, by number.
    Basis,
    /// Ticks between two turns to the target, or 0 for a projectile that does not follow it.
    HomingPeriod,
    /// The numbers from 1 to this one that have a bit in common with the number.
    SharingBits(i64),
    /// A piece of the file of the model of the borg when it has a mark, or of the scene every borg shares.
    Piece,
    /// A piece of the scene every borg shares when it has a mark, or of the file of the model of the borg.
    SharedPiece,
    /// A swing of the borg, or the one that has the volumes of several.
    Swing,
    /// A swing every borg can start.
    CommonSwing,
    /// A jet, by its record, or nothing when it is negative.
    Jet,
    /// A trail, by its record, or nothing when it is negative.
    Trail,
    /// Another projectile, by its record in a table, or nothing when it is negative.
    Projectile(ProjectileTable),
}
