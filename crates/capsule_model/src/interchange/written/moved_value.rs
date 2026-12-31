/// What a movement changes about a joint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::interchange) enum MovedValue {
    /// Where it is from its parent.
    Translation,
    /// Its angles around X, Y and Z in radians, which are applied in that order.
    Rotation,
    /// Its size along each axis.
    Scale,
}
