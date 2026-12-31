use std::io;
use std::path::PathBuf;

use capsule_content::layer::LayerError;
use capsule_network::fingerprint::LabelError;
use thiserror::Error;

/// Why it is impossible to tell what a game is made of.
#[derive(Debug, Error)]
pub enum FingerprintError {
    /// The definitions cannot be read again.
    #[error("cannot read the definitions again")]
    Definitions(#[from] LayerError),
    /// A file cannot be read again.
    #[error("cannot read `{}` again", path.display())]
    File {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// Something has a name that the other computers would refuse.
    #[error("`{name}` is not a name the other computers can read")]
    Name {
        /// The name.
        name: String,
        /// Why.
        #[source]
        source: LabelError,
    },
}
