//! Names written with the letters of a font, for those the game has no picture of.

mod letter_mask;
mod letter_style;
mod lettering;

use letter_mask::LetterMask;
pub use letter_style::LetterStyle;
pub use lettering::{Lettering, UnreadableFont};
