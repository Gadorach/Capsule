use super::Plane;

/// Width of a macroblock, in pixels.
const MACROBLOCK: usize = 16;
/// Pixels that share a colour on each axis.
const SHARING: usize = 2;

/// A picture as the stream has it: its brightness, and its colours at half its size.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilmFrame {
    /// Width and height of what is shown, in pixels.
    pub size: [usize; 2],
    /// Brightness.
    pub brightness: Plane,
    /// Difference with the blue.
    pub blue: Plane,
    /// Difference with the red.
    pub red: Plane,
}

impl FilmFrame {
    /// A picture of a size, which is made of whole macroblocks.
    pub(in crate::video) fn new(size: [usize; 2]) -> Self {
        let whole = size.map(|length| length.next_multiple_of(MACROBLOCK));
        let shared = whole.map(|length| length / SHARING);
        Self {
            size,
            brightness: Plane::new(whole),
            blue: Plane::new(shared),
            red: Plane::new(shared),
        }
    }
}
