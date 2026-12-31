use std::ops::Range;

/// A function of a script, as it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlinedFunction {
    /// Its name.
    pub name: String,
    /// Names of what it is given.
    pub parameters: Vec<String>,
    /// What is written just before it, without the marks of the comments.
    pub comment: String,
    /// Whether it uses the value it is written after, which its script calls `this`.
    pub uses_this: bool,
    /// Where it is, in bytes, its comment being before.
    pub range: Range<usize>,
    /// The lines it is on, the first one of the script being 0.
    pub lines: Range<usize>,
}
