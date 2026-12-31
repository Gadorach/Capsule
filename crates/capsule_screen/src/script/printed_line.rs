/// Something a script writes for whoever makes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintedLine {
    /// What is written.
    pub text: String,
    /// The line of the script that writes it, the first one being 0, when it is known.
    pub line: Option<usize>,
}
