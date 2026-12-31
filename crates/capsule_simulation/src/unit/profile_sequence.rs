use capsule_content::definition::borg::sequence::SequenceDefinition;
use rhai::ImmutableString;

/// A sequence of a borg, ready to be played.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileSequence {
    /// The steps.
    pub definition: SequenceDefinition,
    /// For each step, name of the clip it starts among the ones of the borg.
    pub clips: Vec<Option<ImmutableString>>,
}
