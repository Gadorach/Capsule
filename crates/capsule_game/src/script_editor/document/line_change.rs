/// How a line is not what it was in the original script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineChange {
    /// It is new.
    Added,
    /// It replaces another one.
    Changed,
    /// Some lines are missing just before it.
    AfterRemoved,
}
