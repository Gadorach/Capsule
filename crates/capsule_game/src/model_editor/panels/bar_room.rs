/// How much of what the view shows has buttons of its own in a bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BarRoom {
    /// Everything.
    Wide,
    /// How the surfaces are drawn, the rest being in a menu.
    Narrow,
    /// Nothing, as all of it is in the menu.
    Narrowest,
}
