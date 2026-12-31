use std::path::PathBuf;

/// What becomes of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    /// The file.
    pub path: PathBuf,
    /// Its new text, or nothing when it goes away.
    pub text: Option<String>,
}
