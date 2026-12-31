/// What a word of a script is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WordKind {
    /// Something for the reader.
    Comment,
    /// A word of the language.
    Keyword,
    /// The name of a variable, of a function or of a field.
    Name,
    /// A number.
    Number,
    /// A text or a character, with its quotes.
    Text,
    /// An operator, a bracket or a separator, one character at a time.
    Symbol,
}
