/// Where a script was in one of its functions when it failed, the first line and the first column being 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaultStep {
    /// The function, or nothing in one without any name and outside all of them.
    pub function: Option<String>,
    /// The line.
    pub line: usize,
    /// The letter of the line.
    pub column: usize,
}
