use fbxcel::low::v7400::AttributeValue;
use glam::Vec3;

/// What a property of an object is worth, which says how the file describes it too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum PropertyValue<'a> {
    Integer(i32),
    /// One of the choices of a list.
    Choice(i32),
    Double(f64),
    /// A number that a movement can change.
    Number(f64),
    Text(&'a str),
    /// A moment, in the unit of the format.
    Moment(i64),
    Colour(Vec3),
    Vector(Vec3),
    /// Where a node is from its parent.
    Translation(Vec3),
    /// The angles of a node in degrees.
    Rotation(Vec3),
    /// The size of a node.
    Scale(Vec3),
}

impl PropertyValue<'_> {
    /// Property of a node that says where it is.
    pub(super) const TRANSLATION: &'static str = "Lcl Translation";
    /// Property of a node that says how it is turned.
    pub(super) const ROTATION: &'static str = "Lcl Rotation";
    /// Property of a node that says its size.
    pub(super) const SCALE: &'static str = "Lcl Scaling";

    /// The attributes of the property that has this value: its kind, what it is, whether movements change it, itself.
    pub(super) fn attributes(self, name: &str) -> Vec<AttributeValue> {
        const MOVED: &str = "A";
        let (kind, meaning, change) = match self {
            Self::Integer(_) => ("int", "Integer", ""),
            Self::Choice(_) => ("enum", "", ""),
            Self::Double(_) => ("double", "Number", ""),
            Self::Number(_) => ("Number", "", MOVED),
            Self::Text(_) => ("KString", "", ""),
            Self::Moment(_) => ("KTime", "Time", ""),
            Self::Colour(_) => ("Color", "", MOVED),
            Self::Vector(_) => ("Vector3D", "Vector", ""),
            Self::Translation(_) => (Self::TRANSLATION, "", MOVED),
            Self::Rotation(_) => (Self::ROTATION, "", MOVED),
            Self::Scale(_) => (Self::SCALE, "", MOVED),
        };
        let mut attributes: Vec<AttributeValue> = [name, kind, meaning, change].map(Into::into).to_vec();
        match self {
            Self::Integer(value) | Self::Choice(value) => attributes.push(value.into()),
            Self::Double(value) | Self::Number(value) => attributes.push(value.into()),
            Self::Text(value) => attributes.push(value.into()),
            Self::Moment(value) => attributes.push(value.into()),
            Self::Colour(value)
            | Self::Vector(value)
            | Self::Translation(value)
            | Self::Rotation(value)
            | Self::Scale(value) => {
                attributes.extend(value.to_array().map(|value| f64::from(value).into()));
            }
        }
        attributes
    }
}
