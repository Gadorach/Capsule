/// Part of something that is struck, which what is seen there follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::battle) enum StruckPart {
    /// A joint of its skeleton, or its feet.
    Joint(Option<usize>),
    /// A shield that it holds, by its name.
    Shield(String),
}

impl StruckPart {
    /// Joint it is, if it is one.
    pub(in crate::battle) const fn joint(&self) -> Option<usize> {
        match self {
            Self::Joint(joint) => *joint,
            Self::Shield(_) => None,
        }
    }
}
