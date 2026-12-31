/// How a script writes a function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FunctionUse {
    /// With what it is given between brackets.
    Call,
    /// As a field of a value, which it cannot change.
    Read,
    /// As a field of a value, which it can change.
    Change,
}
