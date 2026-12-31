/// What the opacity of a surface does.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Transparency {
    /// Nothing: the surface hides what is behind it.
    #[default]
    Opaque,
    /// The surface has holes where the opacity is under a limit, from 0 to 1.
    Holes(f32),
    /// The surface mixes with what is behind it.
    Mixed,
}
