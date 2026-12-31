use rhai::ImmutableString;

/// The gun an action uses.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GunState {
    /// Its name, empty when the guns come back to what the clips play.
    pub name: ImmutableString,
    /// Whether it stays where it is instead of following the target.
    pub is_held: bool,
    /// Whether it cannot get closer to its target.
    pub is_aimed: bool,
}
