/// Where a change of a piece counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scope {
    /// On one screen.
    #[default]
    Screen,
    /// On all those that show the file.
    EveryScreen,
}
