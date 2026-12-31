use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::fmt;

use capsule_content::definition::LetteringDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_model::texture::TextureImage;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};

use crate::launcher::look::{LetterFonts, LookColour};

/// Names of the pictures among those of the menus.
const WORDS_NAME: &str = "words";
const LOGO_NAME: &str = "logo";
/// Frames that the picture of words that are no longer written stays for.
const KEPT_FRAMES: u64 = 2;

/// The pictures of what comes before the game, each one being made once.
pub struct LauncherPictures {
    fonts: LetterFonts,
    words: RefCell<HashMap<WordKey, DrawnWords>>,
    logo: OnceCell<TextureHandle>,
}

/// Some words as they are asked.
#[derive(Debug, Clone, Copy)]
pub struct AskedWords<'a> {
    /// The words.
    pub text: &'a str,
    /// Name of their letters.
    pub style: &'a DefinitionId,
    /// Their letters.
    pub definition: &'a LetteringDefinition,
    /// Pixels of a unit of their letters.
    pub density: f32,
    /// Their colour.
    pub colour: LookColour,
}

/// What two pictures that are alike have in common.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct WordKey {
    text: String,
    style: DefinitionId,
    density: u32,
    colour: LookColour,
}

/// A picture, and the last frame it was in.
struct DrawnWords {
    picture: TextureHandle,
    frame: u64,
}

impl LauncherPictures {
    /// Draws the words with some fonts.
    pub fn new(fonts: LetterFonts) -> Self {
        Self {
            fonts,
            words: RefCell::default(),
            logo: OnceCell::new(),
        }
    }

    /// How many pixels wide some words are.
    pub fn width(&self, words: AskedWords) -> usize {
        let AskedWords {
            text,
            definition,
            density,
            colour,
            ..
        } = words;
        let letters = self.fonts.letters(definition, density, colour, text);
        letters.map_or(0, |letters| letters.width(text))
    }

    /// The picture of some words, the middle of their capitals being halfway up, unless there is no font at all.
    pub fn words(&self, menus: &Context, words: AskedWords) -> Option<TextureHandle> {
        let AskedWords {
            text,
            style,
            definition,
            density,
            colour,
        } = words;
        let key = WordKey {
            text: text.to_owned(),
            style: style.clone(),
            density: density.to_bits(),
            colour,
        };
        let frame = menus.cumulative_frame_nr();
        let mut drawn = self.words.borrow_mut();
        if let Some(words) = drawn.get_mut(&key) {
            words.frame = frame;
            return Some(words.picture.clone());
        }
        drawn.retain(|_, words| words.frame + KEPT_FRAMES >= frame);
        let image = self.fonts.letters(definition, density, colour, text)?.draw(text);
        let picture = load(menus, WORDS_NAME, &image);
        let words = DrawnWords {
            picture: picture.clone(),
            frame,
        };
        drawn.insert(key, words);
        Some(picture)
    }

    /// The picture of the name of the game.
    pub fn logo(&self, menus: &Context, image: &TextureImage) -> &TextureHandle {
        self.logo.get_or_init(|| load(menus, LOGO_NAME, image))
    }
}

impl fmt::Debug for LauncherPictures {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LauncherPictures")
            .field("fonts", &self.fonts)
            .finish_non_exhaustive()
    }
}

/// Gives a picture to the menus.
fn load(menus: &Context, name: &str, image: &TextureImage) -> TextureHandle {
    let size = [image.width, image.height].map(|side| side as usize);
    let image = ColorImage::from_rgba_unmultiplied(size, &image.pixels);
    menus.load_texture(name, image, TextureOptions::LINEAR)
}
