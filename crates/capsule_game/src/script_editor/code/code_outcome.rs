use capsule_content::definition::common::DefinitionId;

/// What the player asks from the text of a script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodeOutcome {
    /// Go to a function of a shared script.
    Definition {
        /// The shared script.
        script: DefinitionId,
        /// The line of the function, the first one being 0.
        line: usize,
    },
    /// Go to a line whose number the player gives.
    AskLine,
}
