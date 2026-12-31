use std::io;
use std::path::PathBuf;

use capsule_content::modification::ModificationError;
use capsule_script::link::LinkError;
use rhai::{EvalAltResult, ParseError};
use thiserror::Error;

use super::ScriptPlace;

/// Why a script cannot be used.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ScriptError {
    /// An expression is not valid.
    #[error("in {place}")]
    InvalidExpression {
        /// The expression.
        place: ScriptPlace,
        /// The failure.
        #[source]
        source: ParseError,
    },
    /// An expression assigns something that does not exist or cannot change.
    #[error("in {place}: nothing named `{target}` can be changed")]
    UnknownTarget {
        /// The expression.
        place: ScriptPlace,
        /// The unknown name.
        target: String,
    },
    /// An expression fails.
    #[error("in {place}")]
    Evaluation {
        /// The expression.
        place: ScriptPlace,
        /// The failure.
        #[source]
        source: Box<EvalAltResult>,
    },
    /// An expression gives a value of the wrong type.
    #[error("in {place}: {expected} is expected, not a value of type `{actual}`")]
    WrongType {
        /// The expression.
        place: ScriptPlace,
        /// What is expected.
        expected: &'static str,
        /// Type of the value.
        actual: String,
    },
    /// A definition cannot be given to the scripts.
    #[error("cannot give {place} to the scripts")]
    Conversion {
        /// The definition.
        place: ScriptPlace,
        /// The failure.
        #[source]
        source: Box<EvalAltResult>,
    },
    /// A script cannot be joined with the ones it uses.
    #[error("cannot use {place}")]
    Link {
        /// The script.
        place: ScriptPlace,
        /// The failure.
        #[source]
        source: LinkError,
    },
    /// The scripts of a mod cannot be listed.
    #[error(transparent)]
    Modification(#[from] ModificationError),
    /// The script of a mod cannot be read.
    #[error("cannot read `{path}`", path = path.display())]
    Unreadable {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: io::Error,
    },
    /// The script of a mod is not valid.
    #[error("in `{path}`", path = path.display())]
    InvalidScript {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: ParseError,
    },
    /// The script of a mod fails.
    #[error("in `{path}`, in the function `{function}`", path = path.display())]
    Hook {
        /// The file.
        path: PathBuf,
        /// The function.
        function: &'static str,
        /// The failure.
        #[source]
        source: Box<EvalAltResult>,
    },
}
