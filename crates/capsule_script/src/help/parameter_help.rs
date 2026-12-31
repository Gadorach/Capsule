/// Something a function is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterHelp {
    /// Its name, which is empty when nobody gave one.
    pub name: String,
    /// Its type, which is empty when it can be anything.
    pub kind: String,
}
