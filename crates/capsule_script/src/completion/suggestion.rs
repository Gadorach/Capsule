use crate::help::FunctionHelp;

/// What a suggestion is.
#[derive(Debug, Clone, PartialEq)]
pub enum SuggestionKind {
    /// Functions or fields of the same name.
    Function(Vec<FunctionHelp>),
    /// Something the content of the game tells, with its value.
    Value(String),
    /// A text a function knows.
    Text,
    /// A word that is already in the script.
    Word,
}

/// Something that can be written.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    /// What is written.
    pub text: String,
    /// What it is.
    pub kind: SuggestionKind,
}
