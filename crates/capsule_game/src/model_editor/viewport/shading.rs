/// How the surfaces of the model are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shading {
    /// As in the game.
    #[default]
    Rendered,
    /// In plain grey.
    Solid,
    /// Only their edges.
    Wire,
}

impl Shading {
    /// Every way, with the name of its text.
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Rendered, "rendered"),
        (Self::Solid, "solid"),
        (Self::Wire, "wireframe"),
    ];
}
