use capsule_content::definition::borg::combat::{SwingHit, SwingShell, SwingSolid};

/// What a swing is made of.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SwingParts<'a> {
    /// What it strikes with.
    pub(crate) hits: &'a [SwingHit],
    /// What it can be struck on.
    pub(crate) shells: &'a [SwingShell],
    /// What is solid in it.
    pub(crate) solids: &'a [SwingSolid],
}
