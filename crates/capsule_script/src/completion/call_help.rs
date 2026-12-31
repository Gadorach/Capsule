use crate::help::FunctionHelp;

/// The function that is being given something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallHelp {
    /// Every function that can be the one.
    pub functions: Vec<FunctionHelp>,
    /// Position of what is being written among what the function is given between the brackets.
    pub index: usize,
}
