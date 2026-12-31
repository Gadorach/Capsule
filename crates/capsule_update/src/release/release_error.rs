/// A text does not tell what a release is made of.
#[derive(Debug, thiserror::Error)]
pub enum ReleaseError {
    /// It does not have the shape of a release.
    #[error("the list of a release cannot be read")]
    Unreadable(#[from] toml::de::Error),
    /// It cannot be written.
    #[error("the list of a release cannot be written")]
    Unwritable(#[from] toml::ser::Error),
    /// A file leads out of the folder of the game, or to what does not belong to the release.
    #[error("`{path}` is not the path of a file of a release")]
    Path {
        /// Its path.
        path: String,
    },
    /// The file that starts the game is not in the list.
    #[error("the release does not have its own program `{program}`")]
    NoProgram {
        /// Its path.
        program: String,
    },
    /// A file is too large.
    #[error("`{path}` takes too much room for a release")]
    TooLarge {
        /// Its path.
        path: String,
    },
}
