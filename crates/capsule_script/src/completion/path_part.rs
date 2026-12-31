/// A step from a value to one it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PathPart<'a> {
    /// A field.
    Field(&'a str),
    /// A function, with the text it is given first.
    Call(&'a str, Option<&'a str>),
    /// What is between square brackets, when it is a text.
    Index(Option<&'a str>),
}
