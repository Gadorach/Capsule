use capsule_disc::executable::DolExecutableError;
use thiserror::Error;

/// Why a projectile, or a part of a borg, cannot be read with a layout.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum LayoutError {
    /// No layout has that name.
    #[error("the layout `{layout}` does not exist")]
    UnknownLayout {
        /// The layout.
        layout: String,
    },
    /// Layouts complete each other in a circle.
    #[error("the layout `{layout}` completes itself")]
    CircularLayout {
        /// The layout.
        layout: String,
    },
    /// The profile of the disc does not say where a table is.
    #[error("the profile of the disc has no table `{table}` for the layout `{layout}`")]
    MissingTable {
        /// The layout.
        layout: String,
        /// The table.
        table: String,
    },
    /// The borg does not say in which table the records are.
    #[error("the layout `{layout}` needs the name of a table")]
    UnnamedTable {
        /// The layout.
        layout: String,
    },
    /// A record cannot be read.
    #[error("cannot read a record of the layout `{layout}`")]
    Record {
        /// The layout.
        layout: String,
        /// The failure.
        #[source]
        source: DolExecutableError,
    },
    /// The scene of a piece cannot be written as a table.
    #[error("cannot write the scene of a piece of the layout `{layout}`")]
    Scene {
        /// The layout.
        layout: String,
        /// The failure.
        #[source]
        source: toml::ser::Error,
    },
    /// What a projectile carries cannot be written as a table.
    #[error("cannot write what a projectile of the layout `{layout}` carries")]
    Carried {
        /// The layout.
        layout: String,
        /// The failure.
        #[source]
        source: toml::ser::Error,
    },
    /// What has been read is not what the layout is for.
    #[error("the layout `{layout}` does not give a valid definition")]
    Definition {
        /// The layout.
        layout: String,
        /// The failure.
        #[source]
        source: Box<toml::de::Error>,
    },
}
