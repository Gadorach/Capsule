use crate::script_editor::document::ScriptPlace;

/// A place the scripts went through before they failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailureStep {
    /// The function, when it has a name.
    pub function: Option<String>,
    /// Where it is.
    pub place: ScriptPlace,
}
