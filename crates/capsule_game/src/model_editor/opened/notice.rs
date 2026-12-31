use capsule_modelling::session::EditFailure;

/// What the player is told about the last thing done.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    /// It cannot be done to what is selected.
    Refused(EditFailure),
    /// It has failed.
    Failed(String),
}
