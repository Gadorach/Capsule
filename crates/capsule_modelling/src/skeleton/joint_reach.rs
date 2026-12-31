/// What a joint takes with it when it goes elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JointReach {
    /// What it carries and the joints below it.
    #[default]
    Branch,
    /// Nothing: only the place it turns around changes.
    Alone,
}
