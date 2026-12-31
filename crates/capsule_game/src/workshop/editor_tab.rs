/// An editor of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorTab {
    /// What the game knows.
    #[default]
    Content,
    /// The screen under the window.
    Screens,
    /// The scripts of the screens.
    Scripts,
    /// The models.
    Models,
}

impl EditorTab {
    /// The editors in their order in the window, with the names of their titles.
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Content, "content"),
        (Self::Screens, "screens"),
        (Self::Scripts, "scripts"),
        (Self::Models, "models"),
    ];
}
