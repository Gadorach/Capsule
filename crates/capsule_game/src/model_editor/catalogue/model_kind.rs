/// What a model is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModelKind {
    /// A borg.
    Borg,
    /// A place to fight in.
    Stage,
    /// Something that stands on a stage.
    Obstacle,
    /// Something that is only seen, for a moment.
    Effect,
    /// The pieces of a screen.
    Screen,
    /// A file of a mod that nothing else names.
    Mod,
    /// A file of the disc that nothing else names.
    File,
}

impl ModelKind {
    /// Every kind, in the order of the list.
    pub const ALL: [Self; 7] = [
        Self::Borg,
        Self::Stage,
        Self::Obstacle,
        Self::Effect,
        Self::Screen,
        Self::Mod,
        Self::File,
    ];

    /// Name of its title among the texts of the interface.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Borg => "borgs",
            Self::Stage => "stages",
            Self::Obstacle => "obstacles",
            Self::Effect => "effects",
            Self::Screen => "screens",
            Self::Mod => "mods",
            Self::File => "files",
        }
    }
}
