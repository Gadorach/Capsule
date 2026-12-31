use std::error::Error;
use std::fmt::Debug;

/// Why a file beside another one cannot be read.
pub type NeighbourError = Box<dyn Error + Send + Sync>;

/// Gives the files that are beside another one.
pub trait Neighbours: Debug {
    /// Reads a file, `name` being relative to the folder of the one that names it.
    ///
    /// # Errors
    /// Fails when the file is missing or cannot be read.
    fn read(&self, name: &str) -> Result<Vec<u8>, NeighbourError>;
}
